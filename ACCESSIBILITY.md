# ![Alt text](./media/logo/silimaLogoWhite.svg)

Silima is a classroom-oriented application that allows students to collectively control a video game by submitting inputs through a web browser. Accessibility is a development priority: students should be able to participate meaningfully regardless of disability, input method, or access.

## Current accessibility status

Silima is under active development and has not undergone a formal accessibility audit. The project aims to meet applicable [WCAG 2.2 Level AA](https://www.w3.org/TR/WCAG22/) requirements for its web interfaces. **This is a development target, not a claim of conformance.**

The current design provides the following foundations:

- Students interact through a web browser rather than installing specialized software.
- Deliberative voting modes allow students to submit individual votes during a voting window, providing an opportunity to participate without executing every input in real time. The instructor can select a mode and voting interval to suit the needs of the class.
- Gameplay is hosted on the instructor's computer, rather than requiring students to run an emulator on their own devices.
- The instructor retains direct control of the game and can intervene when necessary.
- The administrator can pause collective input transmission and adjust the voting interval during a session.
- The student controller uses native HTML buttons and displays connection status. Decorative background animations respect the browser's reduced-motion preference.
- The administrator dashboard displays poll results using button labels, vote counts, and visual bars, and provides access to session information through labeled controls.

These design characteristics do not guarantee accessibility. Compatibility with assistive technology, keyboard-only operation, display scaling, and accessible voting feedback has not been formally verified.

## Accessibility development roadmap

The following checklist identifies requirements and proposed improvements. Checked items identify implemented functionality, not a completed accessibility audit. Where testing or more extensive improvements remain necessary, these are listed separately.

### Visual impairments and color vision deficiencies

- [ ] Provide accessible names for controller buttons, reaction icons, and other interactive elements.
- [x] Use native HTML buttons for controller inputs and provide a connection-status region.
- [ ] Test semantic HTML controls and screen-reader compatibility, including announcements for connection status, submitted votes, and voting results without excessive interruptions.
- [ ] Meet contrast targets of 4.5:1 for ordinary text and 3:1 for large text and applicable interface components.
- [x] Present administrator poll results using text labels and counts in addition to visual bars.
- [ ] Provide accessible voting feedback on the student controller and verify equivalent text for vote charts and interface states.
- [ ] Support browser zoom, text resizing, and responsive layouts without obscuring essential controls.
- [ ] Provide a simplified, text-based controller layout as an alternative to the graphical gamepad.

### Physical and motor disabilities

- [ ] Ensure all essential student and instructor controls can be operated using a keyboard, without keyboard traps, with visible focus indicators.
- [ ] Support configurable keyboard bindings where appropriate, without requiring simultaneous presses, rapid repetition, or precise pointer movement.
- [ ] Make touch targets generously sized and separated; aim for at least 44 × 44 CSS pixels for controller buttons.
- [ ] Test compatibility with switch access, alternative keyboards, and other assistive input devices that emulate keyboard or pointer input.
- [x] Provide instructor-configurable voting intervals and deliberative voting modes.
- [ ] Test participation at different voting intervals with students who need additional response time.
- [ ] Verify that repeated button presses do not grant a participant disproportionate voting influence in modes intended to provide equal voting power. Evaluate the accessibility implications of modes that deliberately vary voting weight or favor rapid inputs.

### Dyslexia, ADHD, and cognitive or learning disabilities

- [ ] Provide brief, explicit instructions for joining a session, submitting a vote, and interpreting results.
- [ ] Use consistent button positions, readable typography, familiar labels, and plain language.
- [ ] Clearly indicate whether a vote was received, whether it can be changed, and when the next voting window begins.
- [x] Respect the browser's reduced-motion preference for decorative background animations.
- [ ] Provide additional controls to reduce or disable nonessential animations, decorative backgrounds, and future social reactions.
- [ ] Provide a simplified interface that retains essential controls while minimizing distractions.
- [x] Allow instructors to pause collective inputs and extend voting intervals from the administrative interface.
- [ ] Evaluate accessible practice opportunities and ways to participate without time or performance pressure.

### Photosensitivity and sensory sensitivities

- [ ] Avoid decorative flashing and ensure application-generated content meets WCAG flash safety requirements.
- [ ] Provide controls to reduce or disable nonessential motion, effects, and reactions independently of the shared game.
- [ ] Ensure instructors can pause or discontinue gameplay promptly and are aware that third-party games may contain flashing imagery or intense audiovisual effects. Pausing Silima prevents collective inputs but does not pause the emulator or game; the instructor must stop or pause the game separately.

### Joining and participating in a classroom session

- [x] Display connection, disconnection, and connection-error states on the student controller.
- [ ] Provide reconnection feedback and evaluate connection recovery.
- [ ] Avoid requiring personal devices, external accounts, or disclosure of a disability to use accessibility features. Where school devices are unavailable, instructors should provide an equivalent participation option.
- [ ] Keep personal accessibility preferences independent of other students' settings where practical.
- [ ] Verify that the existing administrator password dialog, navigation, and administrative controls are keyboard- and screen-reader-accessible.

## Classroom use and third-party software

Silima provides a voting and controller interface; it does not control the accessibility of RetroArch, the games being played, or the classroom's shared display. An accessible controller does not necessarily make the underlying gameplay accessible. For example, a blind student may be able to submit a vote but still require an accessible description of the current game state.

Users should consider the needs of their students when selecting games, configuring voting intervals, and presenting gameplay. Provide equivalent access to relevant game information, including narration or written descriptions where appropriate, and an alternative means of participation when necessary. Students should not be penalized for using accommodations, assistive technology, or an alternative participation method. Where a gamemode deliberately varies voting power or emphasizes speed, instructors should consider whether the mode creates a barrier to equitable participation. Future typing-based mechanics should include equivalent participation options and should not disadvantage students who use accommodations.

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
