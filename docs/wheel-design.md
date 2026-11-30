# Wheel design

The design tokens and decisions behind the wheel (milestone 2). Settings
(milestone 3) and polish (milestone 7) build on these. The process each time
is the `frontend-design` skill's: plan, review against the brief, build,
critique from screenshots.

## Brief

A utility opened dozens of times a day for under a second. Its job is to let
you hit a target by muscle memory, legible over any wallpaper or app. The
subject is a revolver cylinder, so the visual language comes from
gunsmithing: blued steel, brass cartridge heads, headstamps, and the cylinder
locking into place.

## Tokens

| Token | Hex | Role |
|---|---|---|
| Blued steel | `#263445` | cylinder body (radial shading `#34475D` → `#1A2430` models the light) |
| Steel highlight | `#5B7184` | rim and bore edges, hub stroke, unlit pips |
| Bore | `#000000` | chamber mouths; a bare bore is an empty chamber |
| Brass | `#C29A48` | cartridges for items that run something; primer `#D6B465` |
| Nickel | `#C8CCD0` | cartridges for vault items (passwords) |
| Straw | `#E4CB8A` | hub text, aim ring, keyboard focus, lit pips |
| Stamp ink | `#2B2210` | glyphs and initials struck on brass (≈6:1 on the head) |

Type: Encode Sans (variable, `wdth` 75–125, OFL), bundled from
`@fontsource-variable/encode-sans`. Hub text is 15/20 on the root and 13/16
on sub-wheels, in sentence case. Initials (items without a glyph) are
weight 650.

## Decisions (milestone 2 review)

These revise the first draft in the plan:

1. **Sub-wheels are 75% of the root at every depth**, not 70% per level. A
   third level at 49% would be too small to read or hit.
2. **Chamber count**: a six-shooter for up to six items, 7 or 8 chambers when
   needed, and 8 chambers that spin beyond that. Unused chambers stay bare
   bores, so an item's position never shifts as a group grows to six.
3. **The icon sits in the primer.** The primer is lighter than the head so the
   glyph reads first. It stays in the brass family, keeping nickel for
   passwords.
4. **Groups carry an engraved arrowhead** on the rim outward of their
   chamber. It's narrow on purpose: a near-equilateral triangle turned by
   30° reads as pointing the wrong way.
5. **Reach**: angle selection works up to 1.9× a wheel's radius from its
   center; a click beyond that is empty space and closes the wheel. This
   settles the clash between "click empty space closes" and "the angle picks
   the chamber".
6. **No headstamps.** Labels struck around each cartridge were tried at 8 px
   (root) and 6 px (sub-wheels); the sub-wheel ones didn't read in
   screenshots. They're gone, and the primer grew to 62% of the head so the
   glyph is larger. The hub names the aimed item.

## Critique notes (screenshots, milestone 2)

- The first halo (1.4× radius, 45% black) read as a grey blob on light
  backgrounds and smeared between wheels. It's now a tight shadow just past
  the rim (1.25×).
- The root hub lit up with "Settings" on every open, because the cursor
  starts there. It now lights only once the pointer moves into it.
- Websites without an icon show initials, so four Google sites all show G.
  Favicons (milestone 7) fix this; the hub names the aimed one meanwhile.
- Still to check in the real app: spin-in motion, scroll with a real wheel,
  a busy wallpaper, and 100–200% display scaling.

## Milestone 4 additions

- **App icons.** An app item without a picked glyph shows the app's own
  icon, drawn over the brass head at 1.25× the head's radius so the brass
  rim still frames it. Full-colour icons read faster than any glyph, which
  is what "icons first" asks for. A picked glyph still wins. Rust renders
  icons at 96 px, sharp at 200% scaling.
- **Confirming.** Sleep, Restart, Shut down and Empty trash run on the
  second click (or key press) on the same chamber; aiming anywhere else
  forgets the first. The hub asks "Shut down?" over "Click again" (or "Press
  again"). The longer "Click again to confirm" overflowed a sub-wheel's hub,
  and the question already says what's being confirmed. The wheel asks on
  every system. On Windows, Empty trash then also shows Windows' own
  question, with the number of items: it's the one action nothing undoes.

## Milestone 5 additions

- **Passwords.** Choosing a nickel cartridge copies its password; a
  right-click (or Shift+Enter) copies the user name. Nothing is shown on
  success: the wheel closes and the password is on the clipboard for the
  time Settings gives (20 s by default).
- **The hub warns first.** Aiming at a password while it can't be copied
  puts "Locked" (or "No vault", "Unreadable") under its name, in the muted
  straw of the confirm caption.
- **The master-password plate.** A hub is 90 px across on the root and
  67 px on a sub-wheel, too small for a field, so the first plan's "unlock
  field in the hub" became a plate hung beside the cylinder holding the
  password: blued steel lit from the same corner, the steel-highlight rim,
  a black field sunk into it like a bore, straw text and caret, the aim
  ring's straw as its focus, a nickel padlock (nickel holds secrets). It
  goes under the cylinder, else over, right or left, wherever it's on
  screen and clear of the other open cylinders. The first critique shot
  put it under a sub-wheel, right over the root and its Passwords chamber.
- While it's up the wheel holds still: pointer moves don't aim, a click
  elsewhere or Esc puts it away, Enter unlocks and copies. A wrong password
  empties the field and says so in oxide (`#EF9C84`, ≈5.9:1 on steel).
- It appears with a 140 ms fade and a 4 px drop (or rise, when above):
  motion answering the click. Reduced motion keeps the fade only.
- Without a vault, the plate says so and offers **Set up the vault**, which
  opens Settings on the Vault tab.

## Milestone 7 additions

- **Website icons sit in the primer.** The generic answer, a favicon on a
  white rounded tile, was set aside: the primer is the subject's own frame.
  A site's icon is struck into it like a glyph, at 1.3× the primer's
  radius, so a square icon's corners stay inside the brass. It isn't
  spread over the head the way an app's icon is: favicons are drawn for
  16–32 px and go soft when blown up, and at the primer's size (about
  28 px on the root, 21 px on a sub-wheel) they're in their own range. A
  site without an icon keeps its initial.
- **Sound.** Off by default. The wheel's mechanics get sounds, not UI
  "pops", all metal strikes: noise above a cut-off falling away within a
  few milliseconds, plus a ring of two partials that aren't harmonics of
  each other, so it reads as steel. `src/wheel/sounds.ts` decides which
  from the open cylinders: a new key is a cylinder that just opened, a
  moved turn count one that turned.

  | Moment | Sound | When |
  |---|---|---|
  | The wheel opens | two strikes 28 ms apart, the cylinder coming round and the bolt dropping into its notch; noise above 1.8 kHz, ring 2.35 and 3.8 kHz | 195 ms in, the overshoot's peak |
  | A sub-wheel opens | the same, softer (60%) and higher (2.95, 4.75 kHz), 22 ms apart | 150 ms in, its overshoot |
  | A cylinder turns | one light tick (35%, 3.4 and 5.3 kHz, 6 ms ring) per turn | at once |
  | An item is chosen | the hammer: one firmer, lower strike (1.65 and 2.7 kHz, 20 ms ring) | at once, as the wheel closes |

  A richer version was tried and dropped: six modes per strike at a struck
  steel bar's ratios, a body thump, random variation, a whirr under the
  spin. In the real app it sounded like glass, too ringy; the two-partial
  strikes sound more like a gun.

  Under reduced motion, the locks play at the end of the 120 ms fade.
  Aiming at a chamber stays silent: a tick per chamber swept past was
  offered and turned down as too chatty. A password's hammer falls once
  it's copied, not when a locked vault asks for the master password.
- The first click (a 30 ms band of noise at 3.4 kHz over a 220→110 Hz
  knock, 40% gain) peaked around −23 dBFS for a few milliseconds, with its
  body below what laptop speakers play: in the real app nothing was heard.
  Everything now sits where small speakers are loud, and the main lock
  peaks near −1 dBFS.
- **Reduced motion, checked.** Every motion honours it: the spin-in becomes
  the fade, paged cylinders index without turning, the plate fades without
  its drop, and Settings' dragged rows don't slide. Nothing else animates.
- Not yet screenshotted: no headless browser was available in this
  session. Check website icons on the root and a sub-wheel, at 100% and
  200%, in the real app.

## Easter egg

Holding the left button on a cylinder's hub for a second flicks that
cylinder round (`src/wheel/reel.ts`): the root's, or any sub-wheel's. It's
the signature motion's big brother, so it keeps the same physics:

- **The spin.** Four whole turns in 2.4 s, so it stops where it started.
  It's fastest at the flick and slows at a steady rate, as a cylinder does
  dragging on its bolt, and is still turning (15% of its speed) when the
  bolt catches it: it overshoots by 3° and springs back in 110 ms, the
  same lock as the spin-in's.
- **The sound.** A tick each time a chamber passes the bolt, crowded at
  first and spreading out as it slows, then the reload as it's caught: the
  cylinder hitting the frame (lower, heavier), the latch snapping home
  50 ms later, and a small rattle. It plays even with Sound off: holding
  the hub for a second is asking for it.
- **Holding still.** Moving off the hub or letting go before the second
  is up is a click as before (on the root's hub, Settings). The press that
  flicks it doesn't open Settings when it's let go. While it spins, the wheel ignores the
  pointer, the scroll wheel and keys, except Esc.
- **Reduced motion.** No spin: only the reload sound.

## Motion

- One signature motion: the cylinder spins in (260 ms on the root, 200 ms
  for sub-wheels) and overshoots by 2.5° before settling, like a cylinder
  locking. Reduced motion turns it into a 120 ms fade.
- Turning a paged cylinder indexes one chamber per scroll step (150 ms).
- Nothing moves on its own.

## Interaction

The logic lives in `src/wheel/intent.ts` and is unit-tested.

- The pointer's angle picks the chamber; the hub is a dead zone. On the
  root, the hub is a Settings button.
- Resting on a group for 120 ms opens its sub-wheel outward along the
  chamber's direction. Near a screen edge, or where it would overlap another
  wheel, the direction turns toward the screen center in 15° steps.
- Returning to the chamber that opened a sub-wheel keeps it open. Any other
  chamber or the hub closes it. Overshooting into empty space keeps
  everything open.
- A sub-wheel that turned away from an edge can sit in line with another
  chamber, so the way to it crosses that chamber. While the pointer heads
  for the sub-wheel (inside the cone from where it left the opening chamber
  to the sub-wheel) and keeps closing in, other chambers don't take the
  aim. If it stops for 250 ms on the way, the chamber under it does. A
  click always acts on what's under it.
- Keyboard: 1–9 picks a chamber, arrows move between chambers (turning a
  paged cylinder past either end), Enter or Space runs or opens, Backspace
  goes up a level, Esc closes.
- Sleep, Restart, Shut down and Empty trash wait for a second click or key
  press on the same chamber (`needsConfirmation`).
