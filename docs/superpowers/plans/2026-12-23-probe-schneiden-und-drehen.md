# Probe „Schneiden und Drehen“ Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** A Mac app in which a dart can be moved by cutting and turning, with exact measurements.

**Architecture:** The calculation is a crate of its own (`crates/schnitt-kern`: centimetres, f64, kurbo only). `vectorcraft-tools` translates document groups to pieces and back (the only place that converts cm to pt) and holds the tool; the engine command `schnitt.turn` applies one turn to the document. The tool only sends Begin/Preview/Commit of that command, the panel only sets tool options.

**Tech Stack:** Rust 1.100, kurbo 0.13, egui (as in VectorCraft).

**Spec:** docs/superpowers/specs/2026-12-23-probe-design.md

## Global Constraints

- No code from Seamly. No book pages, basic blocks, measurement sets or designs in the repository, not as test files either: invented shapes only.
- 1 cm = 72/2.54 pt, converted in `crates/tools/src/schnitt/bridge.rs` only.
- Shipped code never panics (workspace lints). Texts are English in the code and German in `de.tsv`.
- Changes to VectorCraft's own files stay small and are listed in `docs/aenderungen-am-original.md`.
- One commit of a turn is one undo step.

## Review Focus

- A cut that starts exactly on an outline point or on the dart's leg: works, or says why; never a zero-length segment.
- A second turn around the same tip after a partial one (outline touches itself): only the lobe next to the cut turns.
- The piece is locked, hidden, or lies in a transformed or isolated group: is not changed / still measures right.
- Esc, undo, tool change or a deleted piece in the middle of a turn: nothing half-done stays.
- The piece is drawn clockwise or mirrored: „closing“ still closes.

### Task 1: Kernel (`crates/schnitt-kern`)
**Produces:** `Node{p,h_in,h_out}`, `Line{nodes,closed}`, `Piece{outline,inner}`; `Cut::plan(&Piece, start, tip, tol) -> Result<Cut, CutError>`; `Side::{A,B}`; `Cut::{smaller(), dart(side)->Option<Dart{angle,legs:(f64,f64),straight}>, area(side), region(side), angle_for(Amount, side), turn(side, angle)->Turned{piece, old_line, pivot, rotation}}`; `Amount::{Percent,Cm,Angle}`; `measure::{seams, area}`.
- [ ] Tests first: cut on edge and on point; crossing/outside/inside-end/along-edge errors; 0/50/100/120 %; areas, seam lengths, equal legs; clockwise and mirrored; repeated turn at the same tip; no dart; unequal legs; curved legs; inner lines cut and turned; closed inner line; property test over random polygons with darts.
- [ ] Register in `xtask/src/layers.rs`; `cargo xtask layers`; commit.

### Task 2: Bridge and engine commands
**Produces:** `vectorcraft_tools::schnitt::bridge::{PT_PER_CM, piece_of(doc,id), write_back}`; commands `schnitt.turn {id,start,tip,side,percent|cm|angle}` and `schnitt.testPiece`.
- [ ] Tests: 100 % on the test piece keeps ids, styles and lengths; undo/redo exact; save/reopen; SVG and PDF square; locked piece refused; commit.

### Task 3: Tool
**Produces:** tool id `schnittTurn`, options `percent`, `cm`, `do` (`close|flip|done|cancel`).
- [ ] Tests with pointer events through `Session`: snap, click closes, drag with catching and ⌥, typed values, Esc, Enter, one undo step, tool change; commit.

### Task 4: Panel, menu, German texts
- [ ] Menu „Schnitt“, dock panel „Schnitt“, `de.tsv`; harness tests; commit.

### Task 5: Name, bundle id, Mac workflow, list of changes
- [ ] `cargo xtask brands`; bundle with ad-hoc signature; commit.

### Task 6: Measure and operate
- [ ] Real window under Xvfb with real pointer events, screenshots, timing; independent review of the whole branch; fix; Mac build.
