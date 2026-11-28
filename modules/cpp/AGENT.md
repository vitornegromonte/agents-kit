<!-- Managed by agent-kit. Project-specific changes belong in CLAUDE.md under "Project notes". -->

# C and C++ rules
<!-- Starter content: none of your existing rules cover C/C++. -->

- Use modern C++ built with CMake; state the standard (default C++20).
- Use RAII and smart pointers; no raw `new` or `delete`.
- Default to `const` and `constexpr`.
- Build with `-Wall -Wextra -Wpedantic`; run ASan and UBSan in debug and test builds.
- Format with `clang-format` and lint with `clang-tidy`.
- Avoid undefined behavior; say so when relying on implementation-defined behavior.
- In pure C, check every return value and document ownership.
