# Computer Use validation

## Baseline and scope

On 12 December 2026 at 17:04:39 AEDT the local Holo Fast server logged a completed prediction. In the same second, AppKit logged a termination request for EditR, the app delegate returned NSTerminateNow and launchd reported a clean exit. The records do not identify the requester. This is compatible with a window lifecycle problem, but does not establish that cause. The helper process that aborted earlier was a different executable.

For a future incident, compare the process ID and timestamp in ComputerUse.log with the system log. A lastWindow event followed by quitRequested and terminated suggests last-window handling. A quitRequested event on its own can also come from explicit Quit or system shutdown. Missing events alone do not prove a crash. Check for a matching process and build in DiagnosticReports. Keep the Release dSYM with the build.

## Reproducible checks

The commands in CONTRIBUTING.md use the existing toolchain and cached dependencies. The Swift suite exercises 500 queued cancellations, 200 rapid replacements, 100 interruptions with two approval waiters, 1,000 malformed coordinate replies and 1,000 invalid point strings. These tests do not drive the desktop.

On this Mac the first synthetic targeting run rejected every OCR result. Vision fast mode returned 0.5 confidence for correctly recognised labels on the sampled controls. Accurate mode with the same 0.85 threshold found 499 of 500 requested control rectangles in 47.46 seconds. The cases vary layout, pixel scale, appearance and font size on a nine-button screen. This measures only the OCR and coordinate mapping path. It does not measure Holo or whole workflow success.

## Fast-only findings

With a 1,024-token context and 640 × 360 synthetic images, the local Holo 0.8B returned zero correct targets in 36 trials per prompt format (JSON, tuple and array). The model sometimes omitted the second JSON key. Extracting numbers from the malformed responses would still have missed the targets. A separate 36-case replay using built-in Vision, the single-frame cache and synthetic control labels correctly located 36 targets. Keep strict decoding. Test the model and OCR separately. These images do not measure general desktop accuracy.

A later cold start with about 3 GiB of free and inactive memory coincided with 411 MiB of new system swap. The monitor unloaded Fast before sending an image. The one-model setting checks memory before a cold load, reserves 2 GiB beyond the larger of the model file size and 3 GiB, and declines inference below 1 GiB of free and inactive memory. These are conservative estimates. Other processes, model context and image sizes affect actual memory use.

## Live validation matrix

Use a separate macOS test account, a temporary EditR support directory and dummy documents. Keep automatic retries off for the Fast baseline. Only use installed models. A run requires a local LM Studio server and the Mac permissions for screen capture and Accessibility.

1. Check that closing the last ordinary window while idle still quits with the menu bar utility off. Repeat with the utility on and check that EditR remains in the menu bar. Confirm explicit Quit works in both modes.
2. Run the same click, type and wait sequence with Fast alone in foreground, background and Go Live. Repeat with each menu bar setting. Check the PID stays constant during hidden windows, approvals and restoration. Inspect the target field for exact punctuation.
3. Move a window during inference, change focus during approval, cancel a pending approval and replace an instruction during a wait. Each stale action should stop before input is posted. Check the replacement alone produces a reply.
4. Simulate a stalled local server and a malformed reply. Check the task exits cleanly, a subsequent request can proceed and no click is automatically repeated.
5. For endurance, repeat benign test-document interactions for one hour, then two hours. Record peak and steady-state resident memory, request latency, verified outcomes, wrong targets, cancellation latency and process exits. Stop on an unintended action. Treat any exit or post-cancellation input as a release blocker.

Live validation and sustained model performance remain unmeasured. The synthetic score cannot substitute for these checks.
