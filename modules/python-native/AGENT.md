<!-- Managed by agent-kit. Project-specific changes belong in CLAUDE.md under "Project notes". -->

# Python native extension rules
<!-- Starter content: none of your existing rules cover Python bindings (PyO3/maturin, pybind11, nanobind, Cython). -->

- Keep the FFI boundary thin and typed.
- Ship `.pyi` stubs for the native module.
- Release the GIL for long native work.
- Avoid hidden copies across the boundary; document ownership and zero-copy behavior for numpy and torch buffers.
- Build with maturin or scikit-build-core.
- Test the Python-facing API from Python, not only with native tests.
