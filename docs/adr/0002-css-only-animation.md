# ADR 0002: CSS-only animation (no Motion libraries)

- **Status:** Accepted
- **Date:** 2026-12-25
- **Deciders:** Ranjith Kumar Dasari

## Context

V1 depended on GSAP, Anime.js and Barba.js. Those libraries added weight and complexity on top of a React SPA. Proposals ranged from CSS-only to CSS + Web Animations API to Motion.

## Decision

- Animation is **plain CSS** (transitions/animations on opacity and transform, typically 120–200 ms).
- Honour `prefers-reduced-motion`.
- The Web Animations API is allowed only where CSS cannot express the effect.
- **Forbidden in the V2 dependency tree:** GSAP, Anime.js, Barba.js, Motion (Framer Motion / `motion`).

## Consequences

- Zero animation runtime dependencies.
- CI / reviews must reject adding the forbidden packages.
- Motion system polish is deferred to M7.
