# Project Name Blueprint

Layout: **Workflow**

## Purpose

Describe the repeating unit of work and what finished artifact leaves this folder.

## Rules

1. Keep `README.md` under ~60 lines so any person or agent can orient in one read.
2. Keep stable rules in `Reference/` and per-run artifacts in `Output/`.
3. Do not advance past a step until its `REVIEW.md` says `Status: pass` (or the owner approves).
4. Store each fact once and link to it with relative paths.
5. Run `veebzy blueprint check .` after structural changes.

## Exceptions

Record any intentional rule exception here with the reason it exists.
