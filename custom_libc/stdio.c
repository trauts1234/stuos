#include "stdio.h"
#include "uapi/errno.h"
#include "uapi/syscalls.h"
#include "stdlib.h"
#include <assert.h>
#include <errno.h>
#include <string.h>
#include "fcntl.h"
#include "unistd.h"

static FILE _stdin = {
    .file_descriptor_number = 0,
    .buffer = EOF
};
static FILE _stdout = {
    .file_descriptor_number = 1,
    .buffer = EOF
};
static FILE _stderr = {
    .file_descriptor_number = 2,
    .buffer = EOF
};

FILE* stdin = &_stdin;
FILE* stdout = &_stdout;
FILE* stderr = &_stderr;

FILE *fopen(const char *pathname, const char *mode) {
    int flags = 0;

    for(const char* curr = mode; *curr; curr++) {
        switch (*curr) {

        case 'w':
        flags |= O_CREAT;
        flags |= O_TRUNC;
        break;

        case 'a':
        flags |= O_CREAT;
        flags |= O_APPEND;
        break;

        case 'r':
        break;

        case 'b'://ignore binary setting
        case '+'://opened with write permissions anyways
        break;

        default:
        abort();
        }
    }
    

    //for now, ignore the rest of mode? r+, etc.

    int fd = open(pathname, flags);

    FILE* output = malloc(sizeof(FILE));
    *output = (FILE) {
        .file_descriptor_number = fd,
        .buffer = EOF,
    };
    return output;
}

int fclose(FILE *stream) {
    struct CloseFDData data = {
        .file_descriptor_number = stream->file_descriptor_number,
    };

    do_syscall(&data, CLOSE_FD_SYSCALL);
    free(stream);

    return 0;
}

int fseek(FILE *stream, long offset, int whence) {
    stream->buffer = EOF;
    return lseek(stream->file_descriptor_number, offset, whence);
}

size_t fread(void *ptr, size_t size, size_t nmemb, FILE *stream) {
    size_t num_bytes = size * nmemb;
    assert(num_bytes != 0);

    //check buffer, read, then prepend buffer
    bool buffered_bytes = (stream->buffer != EOF);
    ssize_t result = read(
        stream->file_descriptor_number,
        buffered_bytes ? ptr+1 : ptr,
        buffered_bytes ? num_bytes-1 : num_bytes
    );
    if(result < 0) {
        perror("fread got an error when trying to read");
        abort();//TODO set ferr and return 0?????
    }
    if(buffered_bytes) {
        // prepend the buffer, clear the buffer, and add one to the number of bytes written (should be ok if result==0 beforehand right?)
        *(char*)ptr = stream->buffer;
        stream->buffer = EOF;
        result++;
    };

    if(result == 0) {
        stream->feof_value = 1;
        return 0;
    }

    if(result % size != 0) {
        perror("read a non-integer amount of items");
        abort();//TODO guarantee that all are written, as this error can totally happen
    }

    return result / size;
}

size_t fwrite(const void *ptr, size_t size, size_t nmemb, FILE *stream) {
    size_t num_bytes = size * nmemb;
    ssize_t result = write(stream->file_descriptor_number, ptr, num_bytes);

    if(result < 0) {
        perror("fwrite got an error when trying to write");
        abort();//TODO set ferr and return 0?????
    }

    if(result % size != 0) {
        abort();//TODO guarantee that an exact number of items are written, as this error can totally happen
    }

    return result / size;
}

int fputs(const char *s, FILE *stream) {
    size_t bytes_to_write = strlen(s);
    size_t num_written = fwrite(s, bytes_to_write, 1, stream);
    if(num_written != 1) {
        abort();//TODO error handling here
    }

    return 0;//no-one actually specifies what this should return
}
int fgetc(FILE *stream) {
    uint8_t buffer[1];
    size_t result = fread(buffer, 1, 1, stream);

    if(result == 0) {
        return EOF;//EOF returned on EOF or error
    }
    
    return *buffer;
}
char *fgets(char *s, int size, FILE *stream) {
    if(size == 0) {
        *s = 0;
        return s;
    }
    uint8_t* start = (uint8_t*)s;
    uint8_t* curr = start;
    while(1) {
        //read n-1 characters
        if (curr-start == size - 1) break;

        int next = fgetc(stream);

        if(next == '\n' || next == EOF) {
            break;
        }
        *curr++ = next;
    }
    
    *curr = 0;//null-terminate string
    return s;
}

int ungetc(int c, FILE *stream) {
    assert(c != EOF);
    assert(stream->buffer == EOF);//todo return error
    stream->buffer = c;
    return c;
}

int fflush (FILE *) {return 0;}//no buffering, so no need to flush

int feof(FILE *stream) {return stream->feof_value;}
int ferror(FILE *stream) {return stream->ferror_value;}

int fileno(FILE *stream) {return stream->file_descriptor_number;}

void perror(const char *s) {
    if(s && *s) {
        fprintf(stderr, "%s: ", s);
    }

    fprintf(stderr, "%s\n", strerror(errno));
}

int fputc(int c, FILE *stream) {
    uint8_t arr[1] = {c};
    size_t ans = fwrite(arr, 1, 1, stream);
    if(ans == 0) return EOF;
    return c;
}
int putc(int c, FILE *stream) {
    return fputc(c, stream);
}
int putchar(int c) {
    return putc(c, stdout);
}

int getc(FILE *stream) {
    return fgetc(stream);
}
int getchar() {
    return getc(stdin);
}

int puts(const char *s) {
    int ans = printf("%s\n", s);
    return ans<0 ? -1 : 0;
}

ssize_t getline(char **lineptr, size_t *n, FILE *stream){
    return getdelim(lineptr, n, '\n', stream);
}

ssize_t getdelim(char **lineptr, size_t *n, int delim, FILE *stream) {
    if(lineptr == NULL || n == NULL || stream == NULL) {
        errno = EINVAL;
        return -1;
    }

    size_t capacity = *n;
    if(*lineptr == NULL || capacity == 0) {
        capacity = 120;
        char *new_lineptr = realloc(*lineptr, capacity);
        if(new_lineptr == NULL) {
            return -1;
        }
        *lineptr = new_lineptr;
        *n = capacity;
    }

    size_t length = 0;
    int next;
    while(1) {
        if(length + 1 >= capacity) {
            capacity *= 2;
            char *new_lineptr = realloc(*lineptr, capacity);
            if(new_lineptr == NULL) {
                return -1;
            }
            *lineptr = new_lineptr;
            *n = capacity;
        }

        next = fgetc(stream);
        if(next == EOF) {
            break;
        }

        (*lineptr)[length++] = next;
        if(next == delim) {
            break;
        }
    }

    (*lineptr)[length] = '\0';
    errno = 0;
    return length ? length : -1;//return -1 if I got nothing???
}