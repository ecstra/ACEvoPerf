---
name: TODO-010-measure-a-full-grid-and-an-online-session
kind: todo
description: every measurement so far is from driving alone, so nobody knows whether the CPU, the GPU or loading holds back a race with many cars
updated: 2026-12-22
links: [docs/research/speed-beyond-the-render-frame.md, plans/free-roam-at-80-fps.md]
author: ecstra
editor: ecstra
status: open
by: agent
area: tooling
born: 2026-12-22
---

## What

Record the development build's timings, PresentMon and the game's own runtime statistics in a race with 1, 10 and 30 computer cars at the Nürburgring, and in one online session while others join.

## Why

The owner wants free roam, normal races and multiplayer to gain alike. The computer's cars run the player's full physics, and players report a third less frame rate with a full grid. No run of ours shows where that time goes.

## Done when

A research doc gives the frame time, the GPU time, the physics and AI load and the slow frames for each of the four runs, and says what holds each one back.
