# atto-leases.rs

Lease acquisition, renewal, expiration and release. Public reusable component of [Atto Open Infra](https://github.com/atto-open-infra). The Rust crate implements a single-resource in-memory lease. Run `cargo test` for expiry, cancellation, scope and overflow cases. Remaining capabilities below are goals.

Allocate exactly one Lease per resource and authority incarnation. Authenticate the owner incarnation externally. Never reuse an authority ID after restart. Serialize validation with the protected mutation. Dropping a guard leaves the lease until expiry. No remote authority, persistence or cross-process clock is provided.

## Architecture and API

Define LeaseId, owner identity, epoch, TTL and renewal outcomes; inject monotonic clocks; use conditional storage updates; distinguish expired from revoked and unknown outcomes.

## Dependencies and boundaries

- [atto-fencing.rs](https://github.com/atto-open-infra/atto-fencing.rs)
- [atto-storage.rs](https://github.com/atto-open-infra/atto-storage.rs)

These are proposed dependencies. No private Atto Infra dependency; product control planes and billing are out of scope.

## Correctness and testing

A lease is not a fence: storage must reject stale epochs even after clock skew or delayed renewal. Document failure assumptions, bounded memory, cancellation, deadlines and retry behavior. Add deterministic simulation, negative tests and formal safety/liveness models. Publish executable conformance evidence; distinguish unexecuted from passing tests.

## Implementation policy

Rust first; progressively implement components in Atto as compiler/runtime support matures. Preserve full AOT, zero-GC capable Atto execution, deterministic reclamation and single/multithread parity where applicable. Provide versioned Rust APIs and Atto bindings.

**Python is blacklisted:** no Python source, scripts, tests, benchmarks, notebooks, generators, build tools, CI/CD or Python runtime/package dependencies. Use Rust, Atto, shell or declarative tooling.

## Roadmap

1. Specify protocol, state transitions and failure model.
2. Implement minimal Rust reference and deterministic tests.
3. Qualify crash recovery, partitions and interoperability.
4. Publish stable interfaces and add Atto implementation/bindings.

## Development

Build commands will be documented once code exists. Follow organization governance; use PRs and AI model/flavor attribution. Do not claim production readiness without evidence.

## Mandatory implementation gates

- Define versioned contracts, explicit failure assumptions and compatibility before implementation.
- Atto execution is fully AOT; no interpreter fallback. JIT is limited to optimization and instrumentation. Static and dynamic linking and dispatch are permitted.
- Enforce deterministic reclamation, bounded memory and cancellation cleanup; qualify single-threaded and multithreaded execution where applicable.
- Pin and review dependencies, use least-privilege CI, prohibit secret leakage and require reproducible negative tests.
- Enforce the Python blacklist in CI, including tracked source and build dependencies; documentation alone is not enforcement.
- Record AI model/flavor in commits and PR metadata. Require reviewed changes and explicit evidence before release.

## Scheduler-driven queue

One host queue per authority/resource pair supports up to 4096 waiters.
Keep tickets in the task cancellation scope. Drive ready on changes and timers,
then claim with the original ticket on resume. The numeric wake ID is only
a hint within one queue. Dropped tickets are pruned on the next queue
operation. The acquire deadline is exclusive. A successful claim starts the
TTL and requires release, retirement or expiry. Retire an incarnation only
after closing scheduler admission. Continued renewal can delay queued work.
This in-memory component does not provide network fencing or durable time.
