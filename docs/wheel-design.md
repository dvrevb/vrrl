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
