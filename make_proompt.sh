#!/bin/sh
set -euo pipefail

FUNC=$1

echo "Write a set of self contained tests for ${FUNC}. do not include a main(). all functions should be static except the entry point: void ${FUNC}_libc_test();"
echo "These tests should assume that they are compiled with gcc and have full access to POSIX/linux libc. They will be run on a temporary virtual machine with root permissions, so creating/deleting files is allowed"
echo "Do not use macros excessively, and write the code concisely as to be neat."
echo "each test function should:"
echo "1. set up the environment, for example creating an unnamed pipe before a test of dup2"
echo "2. run ${FUNC}"
echo "3. check that the state is as expected, including using assert() to ensure that outputs, return values, flags, and functionality are correct"
echo "4. reset the environment, for example calling close() on a file that was opened"
echo "ensure that all niche cases are checked, not just typical use of ${FUNC}. This could(but doesn't have to) include passing 0, NULL, maximum and minimum values, calling from a forked program, different thread, signal handler, causing race conditions, or abusing shared state that libc must implement"
echo "example test code from a previous strtoul test: \n\tcurr = "\\t020000000000000000000000000000000000000000000000000000000000000000000000";\n\tassert(strtoul(curr, &endptr, 0) == ULONG_MAX);\n\tassert(endptr == curr + 73);\n\tassert(errno == ERANGE);"
echo "manpage for ${FUNC} for reference:"
man 3 $FUNC | cat