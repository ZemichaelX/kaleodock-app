# Kaleo Dock app - instructions for Claude

This repo is the Kaleo Dock Windows app: a paid Windows 10/11 app ($6.99 launch price, going up to $9.99 later; one-time, lifetime, 7-day free trial, 3 PCs) that replaces the taskbar with a dock, a morphing Island and seven Scenes (Focus, Game, Stream, Chill, Night, Code, Create).

## Read before you start
- docs/app-kickoff.md - scope, stack, build order and quality bar. This is the plan.
- docs/decisions.md - product facts. Don't invent other facts.
The marketing site lives in a separate repo (ZemichaelX/kaleodock-site). Match its look: Funnel Display + Funnel Sans, scene accent colours, the Clear glass default. Design source: Figma file z9CWaJptH31WsgsGn3m8hi. Widget spacing: docs/widget-layout-rules.md.

## Non-negotiable rules
- Never leave the user without a taskbar. Every way the app can exit (quit, crash, panic, kill, uninstall) must restore the Windows taskbar. Test this first and keep testing it.
- No hidden or undocumented changes to Windows. Settings the user changes on purpose through Kaleo stay as they set them; changes Kaleo makes on its own are put back.
- No admin rights needed.
- No telemetry, no account. Only the license check, the update check and the widgets the user turns on may go online.
- Idle budget: under 1% CPU and under 150MB RAM. Prefer Windows events over polling.
- Never use pure white #FFFFFF in the UI. Never call a style "Liquid Glass" or "iOS".
- Copy: short, specific, human. No exclamation marks, no em dashes, no "seamless", "unlock", "elevate".

## How to work
- Build in the order in docs/app-kickoff.md and stop after step 1 (dock window + safe taskbar hide/restore) so the owner can test it on his Windows 11 PC.
- The owner tests on real Windows. You can't, so for every step write a short "how to test" list in the PR description (what to click, what should happen, what to try that might break it).
- Set up GitHub Actions to build a Windows installer on every PR, so the owner can download and test it without a dev setup.
- One branch and one PR per step.
