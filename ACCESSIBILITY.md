# ![Alt text](./media/logo/silimaLogoWhite.svg)

Silima is a classroom-oriented application that allows students to collectively control a video game by submitting inputs through a web browser. Accessibility is a development priority: students should be able to participate meaningfully regardless of disability, input method, or access.

## Current accessibility status

Silima is under active development and has not undergone a formal accessibility audit. The project aims to meet applicable [WCAG 2.2 Level AA](https://www.w3.org/TR/WCAG22/) requirements for its web interfaces. **This is a development target, not a claim of conformance.**

The current design provides the following foundations:

- Students interact through a web browser rather than installing specialized software.
- Students submit individual votes rather than directly controlling the game, providing an opportunity to participate without executing every input in real time.
- Gameplay is hosted on the instructor's computer, rather than requiring students to run an emulator on their own devices.
- The instructor retains direct control of the game and can intervene when necessary.

These design characteristics do not guarantee accessibility. Compatibility with assistive technology, keyboard-only operation, display scaling, and accessible voting feedback has not been formally verified.

## Accessibility development roadmap

The following checklist identifies proposed requirements and improvements. Unchecked items are not representations of implemented or tested functionality.

### Visual impairments and color vision deficiencies

- [ ] Provide accessible names for controller buttons, reaction icons, and other interactive elements.
- [ ] Use semantic HTML controls and ensure compatibility with screen readers, including announcements for connection status, submitted votes, and voting results without excessive interruptions.
- [ ] Meet contrast targets of 4.5:1 for ordinary text and 3:1 for large text and applicable interface components.
- [ ] Communicate voting results and interface states using text or symbols in addition to color. Provide a textual equivalent for vote charts.
- [ ] Support browser zoom, text resizing, and responsive layouts without obscuring essential controls.
- [ ] Provide a simplified, text-based controller layout as an alternative to the graphical gamepad.

### Physical and motor disabilities

- [ ] Ensure all essential student and instructor controls can be operated using a keyboard, without keyboard traps, with visible focus indicators.
- [ ] Support configurable keyboard bindings where appropriate, without requiring simultaneous presses, rapid repetition, or precise pointer movement.
- [ ] Make touch targets generously sized and separated; aim for at least 44 × 44 CSS pixels for controller buttons.
- [ ] Test compatibility with switch access, alternative keyboards, and other assistive input devices that emulate keyboard or pointer input.
- [ ] Provide instructor-configurable voting intervals and a deliberative voting mode that does not require rapid responses.
- [ ] Ensure repeated button presses do not grant a participant disproportionate voting influence; verify that each participant can contribute equally within a voting window.

### Dyslexia, ADHD, and cognitive or learning disabilities

- [ ] Provide brief, explicit instructions for joining a session, submitting a vote, and interpreting results.
- [ ] Use consistent button positions, readable typography, familiar labels, and plain language.
- [ ] Clearly indicate whether a vote was received, whether it can be changed, and when the next voting window begins.
- [ ] Allow nonessential animations, decorative backgrounds, and social reactions to be reduced or disabled; respect the browser's reduced-motion preference.
- [ ] Provide a simplified interface that retains essential controls while minimizing distractions.
- [ ] Allow instructors to pause the activity, extend voting intervals, and provide practice opportunities without affecting participation.

### Photosensitivity and sensory sensitivities

- [ ] Avoid decorative flashing and ensure application-generated content meets WCAG flash safety requirements.
- [ ] Provide controls to reduce or disable nonessential motion, effects, and reactions independently of the shared game.
- [ ] Ensure instructors can pause or discontinue gameplay promptly and are aware that third-party games may contain flashing imagery or intense audiovisual effects.

### Joining and participating in a classroom session

- [ ] Provide clear connection and reconnection feedback.
- [ ] Avoid requiring personal devices, external accounts, or disclosure of a disability to use accessibility features. Where school devices are unavailable, instructors should provide an equivalent participation option.
- [ ] Keep personal accessibility preferences independent of other students' settings where practical.
- [ ] Ensure any future authentication or administrative dialogs remain keyboard- and screen-reader-accessible.

## Classroom use and third-party software

Silima provides a voting and controller interface; it does not control the accessibility of RetroArch, the games being played, or the classroom's shared display. An accessible controller does not necessarily make the underlying gameplay accessible. For example, a blind student may be able to submit a vote but still require an accessible description of the current game state.

Users should consider the needs of their students when selecting games, configuring voting intervals, and presenting gameplay. Provide equivalent access to relevant game information, including narration or written descriptions where appropriate, and an alternative means of participation when necessary. Students should not be penalized for using accommodations, assistive technology, or an alternative participation method.

Accessibility settings should be available without requiring clients to publicly identify a disability.

## Testing and maintenance

Accessibility should be evaluated as part of development, particularly when modifying the student controller, voting system, administrative interface, or session-joining process. Planned testing includes:

- Manual keyboard-only testing of complete participation workflows.
- Screen-reader testing using NVDA, VoiceOver, and ChromeVox where available.
- Automated checks using axe or equivalent tools, supplemented by manual contrast, zoom, motion, and focus checks.
- Testing with alternative input methods and different voting intervals.
- Feedback from users and, where appropriate and with suitable privacy protections, clients with disabilities.

Automated checks alone do not establish accessibility. Contributors should document relevant testing and any unresolved accessibility barriers when submitting changes.

## Reporting accessibility barriers

Accessibility-related issues may be reported through the repository's GitHub Issues page. Where possible, include the affected interface, browser and operating system, assistive technology (if relevant), steps to reproduce the problem, and its impact on participation.

Do not include user's or client's personally identifiable information in public reports.

This document should be updated as accessibility features are implemented and verified.

## References

- [Web Content Accessibility Guidelines (WCAG) 2.2](https://www.w3.org/TR/WCAG22/)
- [W3C Web Accessibility Initiative](https://www.w3.org/WAI/)
- [WebAIM WCAG Checklist](https://webaim.org/standards/wcag/checklist)
