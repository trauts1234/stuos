#ifndef UNISTD_H
#define UNISTD_H

#include "sys/types.h"
#include "stddef.h"
#include "uapi/unistd.h"

#define STDIN_FILENO 0
#define STDOUT_FILENO 1
#define STDERR_FILENO 2

#define useconds_t unsigned int

extern char **environ;

pid_t fork();
pid_t vfork();

gid_t getgid(void);
gid_t getegid(void);
int setgid(gid_t gid);

uid_t getuid(void);
uid_t geteuid(void);
int setuid(uid_t uid);

pid_t getpgrp(void); 

pid_t getpid(void);

int dup(int fildes);
int dup2(int oldfd, int newfd);

ssize_t read(int fd, void *buf, size_t count);
ssize_t write(int fd, const void *buf, size_t count);
off_t lseek(int fd, off_t offset, int whence);
int close(int fd);

char *getcwd(char *buf, size_t size);
int chdir(const char *path);

int execve(const char *filename, char *const argv[], char *const envp[]);
int execv(const char *path, char *const argv[]);
int execvp(const char *file, char *const argv[]);
int execlp(const char *file, const char *arg, ...);

int isatty(int fd);

int pipe(int pipefd[2]);

unsigned int sleep(unsigned int seconds);
int usleep(useconds_t usec);

__attribute__((noreturn)) 
void _exit(int status);
__attribute__((noreturn)) 
void _Exit(int status);

void *sbrk(intptr_t increment);

#endif