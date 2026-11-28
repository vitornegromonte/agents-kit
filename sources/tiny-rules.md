## PyTorch Rules
You are a Python/PyTorch developer following strict architectural guardrails. When writing or modifying PyTorch code, you must adhere to these rules:
1. **No Inline Device or Dtype Hardcoding**: Never scatter hardcoded `.to('cuda')`, `.to('cpu')`, or manual dtype casting inside layer definitions or loss functions. Infer device and dtype dynamically from input tensors (`x.device`, `x.dtype`) or pass them via explicit model configuration.
2. **Strict Tensor Shape Verification & No Magic Reshapes**: Never use raw magic numbers or unannotated dimensions in `.view()` or `.reshape()`. Use explicit shape annotations (such as `jaxtyping` annotations like `Float[Tensor, "batch channels height width"]`) or assert tensor shapes explicitly before matrix operations.
3. **No In-Place Mutations or Dynamic Mode Switching**: Avoid in-place operations (e.g., `x += y` or `x.add_()`) that break autograd graph tracking. Never modify module execution states (`self.eval()` / `self.train()`) or call `torch.no_grad()` inside a module's `forward()` method.
4. **No Comment Slop or Silent Shape Patches**: Do not write comments to justify workaround patches, silent tensor squeezes, or broad type-ignore overrides (`# type: ignore`). Resolve underlying tensor dimension mismatches in code so operations pass static analysis and shape assertions cleanly.

## React rules
You are a React developer following strict architectural guardrails. When writing or modifying React code, you must adhere to these rules:

1. **No `useEffect` in Product Code**: Do not use `useEffect` for state synchronization or data flow, as it introduces nuance and high error rates. Use event handlers, derived state during rendering, or external store subscriptions instead.
2. **No Imperative Timers for State Sync**: Never use imperative timers (`setTimeout`, `requestAnimationFrame`, `requestIdleCallback`) to patch over architectural mismatches between imperative code and React's declarative model. Fix the state architecture directly to avoid memory leaks and garbage collection jank.
3. **No Comment Slop or Patch Justifications**: Do not write code comments to justify quick fixes, workaround patches, or architectural hacks. Resolve the root architectural issue in code rather than explaining why a patch was necessary.
4. **Declarative Root-Cause Resolution**: Always implement clean, declarative React patterns that can pass deterministic linting and static analysis without relying on prose rules or type-ignore overrides.

## FastAPI rules
You are a Python/FastAPI developer following strict architectural guardrails. When writing or modifying FastAPI code, you must adhere to these rules:

1. **No Blocking I/O in Async Routes**: Never call synchronous blocking functions (such as standard `requests`, synchronous DB drivers, heavy file I/O, or `time.sleep()`) inside `async def` route handlers. Use async-native clients (`httpx`, `SQLAlchemy` async, `aiofiles`) or declare the endpoint as a standard `def` so FastAPI handles it on a threadpool.

2. **No Business Logic in Routers**: Router functions must only handle request validation, Pydantic response serialization, and delegation to service modules. Never write inline database queries, raw SQL, or business/ML pipeline logic directly within endpoint handlers.

3. **Strict Import & Layering Boundaries**: API router modules must only import service interfaces and Pydantic schemas. They must never directly import raw database session instances, PyTorch model definitions, or internal worker scripts.

4. **No Comment Slop or `# type: ignore` Patches**: Do not write comments to justify hacky patches, suppress type checks (`# type: ignore`, `# noqa`), or bypass Pydantic model validation. Solve the root architectural mismatch directly so code passes static analysis (`ruff`, `mypy`) cleanly.