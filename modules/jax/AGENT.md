<!-- Managed by agent-kit. Project-specific changes belong in CLAUDE.md under "Project notes". -->

# JAX rules

- Keep functions pure: no side effects, mutation, or printing inside `jit`; use `jax.debug` to inspect values. <!-- starter -->
- Split PRNG keys explicitly, never reuse a key, and pass keys through functions rather than seeds. <!-- starter -->
- Use `lax.cond`, `lax.scan`, and `lax.while_loop` instead of Python control flow on traced values. <!-- starter -->
- Keep shapes static and log the recompilation count; a recompile in the training loop is a bug. <!-- starter -->
- Use `donate_argnums` for parameters and optimizer state that are replaced every step. <!-- starter -->
- Call `block_until_ready()` when timing; asynchronous dispatch makes unblocked timings wrong. <!-- starter -->
- Do not mix `numpy` and `jnp` inside jitted code; update arrays with `.at[].set()`. <!-- starter -->
- Set the x64 flag and matmul precision explicitly in code or config. <!-- starter -->
- Test that jitted and `jax.disable_jit()` runs agree. <!-- starter -->
