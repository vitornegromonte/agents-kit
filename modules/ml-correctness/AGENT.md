<!-- Managed by agent-kit. Project-specific changes belong in CLAUDE.md under "Project notes". -->

# ML correctness rules

- Under bf16 or fp16, keep softmax, norms, losses, and reductions in fp32, and accumulate in fp32. <!-- starter -->
- Feed raw logits to cross-entropy or `logsumexp`; never compute `log(softmax(x))` by hand. <!-- starter -->
- Set initialization explicitly, and check that the initial loss is about `log(vocab_size)` for a classifier. <!-- starter -->
- Log loss, gradient norm, learning rate, and loss scale every step, and assert that the loss is finite. <!-- starter -->
- Test causality: changing future tokens must not change earlier outputs. <!-- starter -->
- Test batch independence: example `i` must not depend on the other examples in the batch. <!-- starter -->
- Compare against a naive reference implementation at small size; compare cached against full forward, and compiled against eager. <!-- starter -->
- Test padding and masks, including masked means. <!-- starter -->
- Test that training resumed from a checkpoint reproduces the original loss curve. <!-- starter -->
- Derive data order from `(seed, step)` so resuming is exact, and seed each distributed rank separately. <!-- starter -->
- Keep configs in immutable dataclasses with no global state, and log library versions and hardware. <!-- starter -->
- In distributed code, make every rank reach every collective, and log only on rank 0. <!-- starter -->
- Profile before optimizing, and measure peak memory before changing model size. <!-- starter -->
- Prefer `einsum` or `einops` with named dimensions over chained reshapes. <!-- starter -->
