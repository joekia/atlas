# Button

Two buttons: the bracket button for most actions, and the pill for the one main action on a screen.

- **Bracket button** (`.ma-btn`): mono label, uppercase, square, a `line-strong` border, brackets drawn by CSS. Use for secondary actions: Shuffle, Add to queue, Download.
- **Pill** (`.ma-pill`): `ink` fill, `ink-inverse` text, `radius-pill`. One per screen: Play on an album page, Save in a dialog. `.is-ghost` is its outlined variant for a second choice beside it.
- Never colour a button with `signal`, `bitperfect` or `lab`: those colours mean states, not actions.
