#include <pthread.h>
#include <stdio.h>
#include <assert.h>

void *my_thread(void* data) {
    int *casted = data;
    *casted = 5;

    return data;
}

void pthread_test() {
    int x = 0;

    pthread_t tid;
    pthread_create(&tid, NULL, my_thread, &x);

    int *ans;
    pthread_join(tid, &ans);

    assert(ans == &x);
    assert(x == 5);

}