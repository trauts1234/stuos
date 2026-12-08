#include <pthread.h>

void *my_thread(void* data) {
    int *casted = data;
    *casted = 5;

    return data;
}

void pthread_test() {
    int x = 0;

    pthread_t tid;
    pthread_create(&tid, NULL, my_thread, &x);

    //TODO join the thread and check the return pointer and value of x
}