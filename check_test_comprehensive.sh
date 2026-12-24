#!/usr/bin/env bash
set -euo pipefail

# Directory containing the static library
LIB_FILE="./sysroot/usr/lib/libc.a"
# Directory where test files should exist
TEST_DIR="./ports/fuzzing"

# Check if the library exists
if [[ ! -f "$LIB_FILE" ]]; then
    echo "Error: $LIB_FILE not found." >&2
    exit 1
fi

# Check if test directory exists
if [[ ! -d "$TEST_DIR" ]]; then
    echo "Error: $TEST_DIR not found." >&2
    exit 1
fi

# Extract exported function symbols from the static library
# `nm` with `-g` shows global symbols, `-C` demangles C++ names if any
# We want function symbols only. Use `nm --defined-only` to get defined symbols,
# then filter for functions (type 'T' or 't' for text/code section symbols).
# In a static library, symbols from object files are listed.
# We'll use `nm -g` to get global symbols and filter for those in the text section (T/t).

# Get all global function symbols
# `nm` output format: address type name
# We want symbols where type is T (uppercase = global, T = text section)
# Use awk to extract the last field (symbol name) where the second field starts with T or t

symbols=$(nm -g "$LIB_FILE" 2>/dev/null | awk '$2 ~ /^[Tt]/ {print $NF}')

# Initialize array for missing tests
missing=()

# Iterate through each symbol
while IFS= read -r sym; do
    # Skip empty lines
    [[ -z "$sym" ]] && continue
    # skip internal functions
    [[ "$sym" == __* ]] && continue

    # Check if the corresponding test file exists
    test_file="$TEST_DIR/${sym}_libc_test.c"
    if [[ ! -f "$test_file" ]]; then
        missing+=("$sym")
    fi
done <<< "$symbols"

# Print the list of symbols without corresponding test files
if [[ ${#missing[@]} -gt 0 ]]; then
    printf '%s\n' "${missing[@]}"
else
    # No missing tests
    exit 0
fi
