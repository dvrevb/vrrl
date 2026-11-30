# Settings design

The design tokens and decisions behind the Settings window (milestone 3).
Polish (milestone 7) builds on these. The process is the `frontend-design`
skill's: plan, review against the brief, build, critique from screenshots.
The wheel's own design is in `wheel-design.md`.

## Brief

Opened now and then, to arrange the wheel. Its job is to make obvious which
chamber each item lands in, since that's what muscle memory learns, and to
make edits safe to try. The cylinder preview is the one bold thing; the rest
is quiet steel grey, with no gun styling.

## Tokens

Defined in `src/settings/settings.css`. The page follows the system's light
or dark theme.

| Token | Light | Dark | Role |
|---|---|---|---|
| Ground | `#E6E9EC` | `#11171E` | window, tab bar, save bar |
| Pane | `#F4F5F7` | `#18202A` | editing area |
| Sidebar | `#E0E4E8` | `#141B23` | tree |
| Ink | `#1B2531` | `#E2E6EA` | text, current tab, checkboxes |
| Muted ink | `#556170` | `#9AA5B1` | labels, notes, chamber numbers (≥4.7:1 on every surface) |
| Field rule | `#7F8B97` | `#5A6877` | input borders (≥3:1 against the field) |
| Brass | `#C29A48` | same | the Save button and the selected row's bar, nothing else |
| Selected | `#EADCB9` | `#3A311F` | selected row |
| Focus | `#7D5F26` | `#E4CB8A` | keyboard focus ring (dark brass in light, straw in dark) |
| Oxide | `#A3391F` | `#EF9C84` | problems and Delete: rusted steel, not alarm red |

Type: Encode Sans, as on the wheel. Body 14/20. Item names in the form are
24/30 at weight 600 and width 108%, the one typographic flourish. Tree rows
are set slightly condensed (94%) so long names fit; chamber numbers use
tabular figures.

## Layout

```
┌ Wheel  General ──────────────────────────────────────────────────────┐
│ Wheel            │                         GitHub                    │
│  1 › Passwords   │      ( cylinder at     Website in chamber 1 of   │
│  2 ⌄ Websites    │        the wheel's     Websites                  │
│     1 GitHub  ▌  │        real size,      Name       [GitHub      ] │
│     2 Stack Ov…  │        chamber lit )   Web address[https://…   ] │
│  3 › Apps        │                         Icon · Shows on · Move   │
│ [+ Add item]     │                                                  │
├──────────────────┴──────────────────────────────────────────────────┤
│ Unsaved changes                     [Discard changes] [Save changes] │
└──────────────────────────────────────────────────────────────────────┘
```

Left-aligned throughout. Fields put their label in a fixed column on the
left and the control on the right, the same on both tabs.

## Decisions (milestone 3 review)

The plan's first draft was reviewed against what a generic settings window
would be (sidebar nav with icons, content in rounded cards with shadows, iOS
toggles, a blue accent). What changed and why:

1. **Text tabs, no sidebar nav.** Two sections, three since the vault
   arrived; a sidebar would be furniture.
2. **Tree rows carry their chamber number.** It's where the item sits on the
   wheel, clockwise from the top, and the number key that picks it there.
   Items meant for other systems take no chamber, so they show no number and
   say "Not on Windows" instead. Numbers here encode the real order; they're
   not decoration.
3. **The preview is the wheel's own `Cylinder`, at real size** (sub-wheels at
   75%), with only this system's items. Selecting an item lights its chamber
   and names it in the hub; pointing at a chamber names its item; clicking
   selects it. Switching groups replays the spin-in, which is the one motion
   on the page and answers the user's action.
4. **Explicit save.** Edits go to a draft; Save changes (Ctrl+S) checks and
   applies it; Discard changes is the undo. Dragging a row by mistake costs
   nothing. Closing with unsaved changes asks first.
5. **Brass is rationed** to the Save button and the selected row's bar.
   Checkboxes and radios use ink, the icon swatch is plain.
6. **Problems appear when they're useful:** under a field after you leave it,
   on every field after a save attempt, and as a dot on the tree row. A fresh
   item doesn't open covered in red.
7. **No fieldsets for grouped choices.** A rendered `<legend>` doesn't join the
   label column's grid, so radio and checkbox groups are `role="group"`
   divs labelled by their column label.

## Critique notes (screenshots, milestone 3)

- The window's rows were a grid sized for the problem banner; without the
  banner the save bar floated mid-window. It's a flex column now.
- The preview first reserved the cylinder's whole shadow, which squeezed the
  form until Delete wrapped. The box now fits the body, and the shadow spills.
- "Shows on" wrapped as two plus one; the three systems are stacked now.
- The halo reads as a soft grey ring on the light pane. That is how the wheel
  looks on a light wallpaper, so it stays.
- Still to check in the real app: dragging rows, dropping files, the
  shortcut recorder, 150–200% display scaling.

## Milestone 4 additions

- **Pick an app…** opens the system's app list (Start menu apps,
  Applications, installed apps) in a modal: a search field over the list,
  arrow keys and Enter from the field, Esc to close. Rows fetch their icon
  only once scrolled into view. A letter stands in for a missing icon,
  muted so it doesn't outweigh real ones. Picking fills the path, and the
  name too while it's empty or still the previous pick's.
- **Browse…** sits beside every path field (app, start-in folder, browser,
  script file); a file-or-folder item gets **Choose file…** and **Choose
  folder…**. In the narrow form column the buttons wrap under the field,
  which reads as the field's own actions.
- Tree rows, the icon picker's "Automatic" swatch and the preview show an
  app's own icon.
- General gains **Snippets**: put back what was on the clipboard after
  pasting (on by default, shown only where vrrl can paste). Its note says
  plainly that only text comes back.
- A Windows PowerShell item that runs a script file carries a note under
  the file field: Windows may block .ps1 files, and how to allow your own
  (the Settings switch, or `Set-ExecutionPolicy -Scope CurrentUser
  RemoteSigned`), plus `Unblock-File` for downloaded ones. It only
  informs; vrrl never changes the policy.

## Milestone 5 additions

- **A third tab, Vault**, between Wheel and General. The generic answer
  (a security card with a shield icon, a green "Unlocked" pill, toggle
  switches) was set aside: the tab heads with a small nickel cartridge,
  the same one password chambers wear on the wheel, with a padlock or a
  key in its primer, and says the state in a sentence under the name
  ("Unlocked. It locks again after 15 minutes without use, when you lock
  the computer, and when it goes to sleep."). Fields keep the label
  column.
- What it offers follows the state: create (master password twice, at
  least 8 characters, and a plain warning that a forgotten one can't be
  recovered), unlock, **Lock now** under the sentence it acts on (a "Lock"
  row label over a "Lock now" button said it twice), change the master
  password (opens three fields in place), and **Start a new vault…** for a
  forgotten password or an unreadable file, in a dialog that says the old
  file is kept.
- Vault actions happen at once; they aren't drafts. The two timers ("Lock
  after [15] minutes without use", "Clear after [20] seconds on the
  clipboard") are settings, saved with Save changes, and read as sentences
  across the label and the field.
- **Password items** can be added like any other. The form has a user name
  (noting that right-click copies it) and a password field with Show. A
  stored password is fetched only when Show is pressed and forgotten when
  the vault locks; a typed one waits for Save changes like every edit, and
  Discard drops it. Locked, the field becomes the master-password field
  with Unlock; with no vault, a button to the Vault tab.
- Brass stays rationed: Create vault and Unlock are plain buttons.
- **Master-password strength.** The generic answer is a strength bar
  turning red, amber, green. It was set aside, like the green "Unlocked"
  pill: a bar says "how full", but here the useful news is a verdict and
  a reason. So it's one line of the note style under the new-password
  field, written as you type: "Too easy to guess. This is a commonly used
  password. Add more words that are less common." in oxide, since Create
  vault will refuse it; "Weak. Someone with a copy of the vault file could
  guess it." with the reason, "Fair. Another word or two would make it
  strong." and "Strong." in muted ink. The line is always in the DOM
  (empty until something's typed) and `aria-live="polite"`, so screen
  readers hear it change. Screenshots: light with `password123`, dark
  with a three-word passphrase, and the fair line; the note fits the
  field's column without crowding Repeat it.

## Milestone 6 additions

- General gains **Mouse button** under the shortcut, shown only where
  `features.mouseHold` is set: a plain select (None, Middle button, Back
  button, Forward button), no toggle switch. Its note says what holding
  does and that a quick click still reaches the app. The middle button
  adds one more line: apps no longer get middle-button drags.
- With a button chosen, a **Hold for [250] milliseconds** row appears,
  read as a sentence like the vault timers, and under it the checkbox
  "Not while a full-screen app or game is in front" (on by default). Both
  are hidden, and the time isn't validated, while the button is None.
- The rows sit 16 px apart, closer than General's 28 px sections, so the
  button and its timing read as one setting.
- Screenshotted in the real app (Windows, light and dark, with the middle
  button chosen) and reviewed with milestone 7's rows: see below.

## Milestone 7 additions

- General gains two rows after the mouse button, each a checkbox with a
  note, in the Snippets row's pattern: **Website icons** ("Show each
  website's own icon", on by default; the note says vrrl asks each site
  and keeps a copy for a month, and that turned off, vrrl contacts no
  site) and **Sound** ("Play the wheel's clicks", off by default; the note
  says when: a cylinder locking in, one turning, an item chosen). Turning
  it on plays the lock once: it answers the action and lets you hear it
  before saving.
- The icon picker's automatic choice for a website reads "The site's own
  icon" once one has loaded, else "First letter of the name". A website
  added in Settings shows its letter until it's saved: Rust asks only
  about saved sites, so typing an address contacts nothing.
- The window opens at 1120×720, or at 90% of the main screen's free area
  when that's smaller. A 1080p screen at 150% has about 1280×672, so the
  window opens 604 px tall instead of running under the taskbar; at 200%,
  864×464, with the smallest size capped to match.
- Checked in the real app on Windows: website icons appear once saved,
  the window and the wheel follow the display's scaling, and the window
  fits at 150% and 200%.
- Critique from real-app screenshots of the General tab, light and dark:
  the label column holds, the mouse rows read as one setting, notes stay
  muted and short, and checkboxes, the select and the number field keep
  their edges in both themes. Nothing to change. The General tab is now a
  little taller than the default window, so it scrolls; that's fine. The
  Wheel tab was shot in both themes too, and Settings followed the
  wheel's Dark mode action as Windows switched.
