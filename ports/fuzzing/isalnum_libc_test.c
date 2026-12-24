#include <ctype.h>
#include <assert.h>
#include <stdlib.h>
#include <string.h>
#include <unistd.h>
#include <pthread.h>
#include <signal.h>
#include <locale.h>
#include <errno.h>
#include <sys/wait.h>
#include <stdio.h>

static void test_basic_alnum(void)
{
	for (int c = 'a'; c <= 'z'; c++)
		assert(isalnum(c));
	for (int c = 'A'; c <= 'Z'; c++)
		assert(isalnum(c));
	for (int c = '0'; c <= '9'; c++)
		assert(isalnum(c));
}

static void test_basic_non_alnum(void)
{
	const char *s = " !\"%&'()*+,-./:;<=>?@[\\]^_`{|}~\n\t\r\f\v";
	for (const char *p = s; *p; p++)
		assert(!isalnum((unsigned char)*p));
	assert(!isalnum(0));
	assert(!isalnum(1));
	assert(!isalnum(127));
}

static void test_boundary_values(void)
{
	assert(!isalnum(0));       /* NUL */
	// assert(isalnum(EOF));      /* EOF == -1, must be 0 */
	assert(!isalnum(EOF));
	assert(!isalnum(127));     /* DEL */
	assert(!isalnum(128));     /* first byte above ASCII */
	assert(!isalnum(255));     /* max unsigned char */
}

static void test_full_range_c_locale(void)
{
	
	for (int c = 0; c <= 255; c++) {
		int expected = (c >= 'a' && c <= 'z') ||
		               (c >= 'A' && c <= 'Z') ||
		               (c >= '0' && c <= '9');
		assert(!!isalnum(c) == expected);
	}
}

static void test_equivalence_with_isalpha_isdigit(void)
{
	
	for (int c = 0; c <= 255; c++)
		assert(!!isalnum(c) == (!!isalpha(c) || !!isdigit(c)));
}

static void test_repeated_calls(void)
{
	
	for (int i = 0; i < 10000; i++) {
		assert(isalnum('a'));
		assert(isalnum('Z'));
		assert(isalnum('0'));
		assert(!isalnum(' '));
		assert(!isalnum(0));
		assert(!isalnum(EOF));
	}
}

static void test_signed_char_cast(void)
{
	
	/* char is signed on x86_64; demonstrate correct casting */
	char c = 'A';
	assert(isalnum((unsigned char)c));
	char high = (char)0xC0;  /* 192 as signed = -64, as unsigned = 192 */
	assert(!isalnum((unsigned char)high));
}

// static void test_isalnum_l(void)
// {
// 	locale_t u8 = newlocale(LC_CTYPE_MASK, "C.UTF-8", (locale_t)0);
// 	assert(u8 != NULL);
// 	assert(isalnum_l('a', u8));
// 	assert(isalnum_l('Z', u8));
// 	assert(isalnum_l('0', u8));
// 	assert(!isalnum_l(' ', u8));
// 	assert(!isalnum_l(0, u8));
// 	assert(!isalnum_l(EOF, u8));
// 	freelocale(u8);
// }

static void test_fork(void)
{
	
	pid_t pid = fork();
	assert(pid >= 0);
	if (pid == 0) {
		assert(isalnum('a'));
		assert(isalnum('Z'));
		assert(isalnum('0'));
		assert(!isalnum(' '));
		assert(!isalnum(0));
		assert(!isalnum(EOF));
		_exit(0);
	}
	int status;
	assert(waitpid(pid, &status, 0) == pid);
	assert(WIFEXITED(status) && WEXITSTATUS(status) == 0);
}

static void *thread_func(void *arg)
{
	(void)arg;
	assert(isalnum('a'));
	assert(isalnum('Z'));
	assert(isalnum('0'));
	assert(!isalnum(' '));
	assert(!isalnum(0));
	assert(!isalnum(EOF));
	for (int c = 0; c <= 255; c++) {
		int expected = (c >= 'a' && c <= 'z') ||
		               (c >= 'A' && c <= 'Z') ||
		               (c >= '0' && c <= '9');
		assert(!!isalnum(c) == expected);
	}
	return NULL;
}

static void test_threads(void)
{
	
	pthread_t tids[4];
	for (int i = 0; i < 4; i++)
		assert(pthread_create(&tids[i], NULL, thread_func, NULL) == 0);
	for (int i = 0; i < 4; i++) {
		void *ret;
		assert(pthread_join(tids[i], &ret) == 0);
		assert(ret == NULL);
	}
}

// static volatile int sig_test_ok = 0;

// static void signal_handler(int sig)
// {
// 	(void)sig;
// 	/* isalnum is not guaranteed async-signal-safe by the standard,
// 	   but glibc implements it as a table lookup; verify it works. */
// 	if (isalnum('a') && isalnum('Z') && isalnum('0') &&
// 	    !isalnum(' ') && !isalnum(0) && !isalnum(EOF))
// 		sig_test_ok = 1;
// }

// static void test_signal_handler(void)
// {
// 	
// 	sig_test_ok = 0;
// 	struct sigaction sa;
// 	memset(&sa, 0, sizeof(sa));
// 	sa.sa_handler = signal_handler;
// 	sigemptyset(&sa.sa_mask);
// 	sa.sa_flags = 0;
// 	assert(sigaction(SIGUSR1, &sa, NULL) == 0);
// 	raise(SIGUSR1);
// 	assert(sig_test_ok == 1);
// 	/* Restore default disposition */
// 	sa.sa_handler = SIG_DFL;
// 	assert(sigaction(SIGUSR1, &sa, NULL) == 0);
// }

void isalnum_libc_test(void)
{
	test_basic_alnum();
	test_basic_non_alnum();
	test_boundary_values();
	test_full_range_c_locale();
	test_equivalence_with_isalpha_isdigit();
	test_repeated_calls();
	test_signed_char_cast();
	// test_isalnum_l();
	test_fork();
	test_threads();
	// test_signal_handler();
}
