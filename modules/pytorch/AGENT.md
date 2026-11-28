<!-- Managed by agent-kit. Project-specific changes belong in CLAUDE.md under "Project notes". -->

# PyTorch rules

- Never hardcode `.to('cuda')`, `.to('cpu')`, or dtype casts inside layers or loss functions. Infer device and dtype from input tensors (`x.device`, `x.dtype`) or pass them through explicit model configuration.
- Move tensors and models to a device only in the trainer or at the call site, never inside modules. <!-- starter -->
- Never use magic numbers or unannotated dimensions in `.view()` or `.reshape()`. Annotate shapes (for example `jaxtyping`: `Float[Tensor, "batch channels height width"]`, enforced at runtime with `beartype` or `typeguard`) or assert them before matrix operations. <!-- starter: runtime-checker clause -->
- Pass an explicit dim to `squeeze` and `unsqueeze`; never call bare `squeeze()`. Resolve shape mismatches in code so they pass static analysis and shape assertions. <!-- starter: reworded -->
- Avoid in-place operations (`x += y`, `x.add_()`) on tensors that require grad or that autograd saves for backward; they are fine under `no_grad`, in optimizer updates, and on buffers. <!-- starter: reworded -->
- Never call `self.eval()`, `self.train()`, or `torch.no_grad()` inside `forward()`. Switch modes with `model.train()` and `model.eval()` at the call site, and use `torch.inference_mode()` for evaluation. <!-- starter: call-site clause -->
- Use `torch.autocast` and `GradScaler` for mixed precision instead of manual dtype casts. <!-- starter -->
- In the training loop, call `zero_grad(set_to_none=True)`, clip gradients before `step()`, and `detach()` tensors you log. <!-- starter -->
- Do not call `.item()` or `.cpu()` inside hot loops; each one forces a host sync. <!-- starter -->
- Register submodules with `nn.ModuleList` or `nn.ModuleDict`, not plain lists, and non-parameter state with `register_buffer`. <!-- starter -->
- Seed `DataLoader` shuffling through `generator` and `worker_init_fn`, and keep data loading out of `forward()`. <!-- starter -->
- Save checkpoints as `state_dict` with optimizer, scheduler, RNG state, and config; load with `torch.load(..., weights_only=True)`. <!-- starter -->
- Compare tensors in tests with `torch.testing.assert_close`, not `allclose`. <!-- starter -->
- Test on a tiny batch that shapes and dtypes are right and that every parameter receives a gradient. <!-- starter -->
- Run `gradcheck` on every custom `autograd.Function`. <!-- starter -->
- Keep `torch.compile` regions free of data-dependent Python control flow, and try activation checkpointing before shrinking the model. <!-- starter -->
