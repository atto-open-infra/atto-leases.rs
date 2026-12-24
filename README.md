# atto-leases.rs

Lease acquisition, renewal, expiration and release. Public reusable component of [Atto Open Infra](https://github.com/atto-open-infra). Initial design; capabilities below are planned, not verified.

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
