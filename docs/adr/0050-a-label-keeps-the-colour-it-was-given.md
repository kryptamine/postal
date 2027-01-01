# A Label keeps the colour it was given

A Label's colour came from a hash of its top-level name over the nine hues
of the Avatars, at the Avatars' faint tint. Five of eleven Labels of a real
Account were the same yellow, and neighbouring hues looked alike. A Label is
known by its colour, so now no two share one while colours are left.

**Given once, then kept.** A Label without a colour gets the least used one,
the first in the palette's order among equals. No other Label changes then:
people learn the colours of their Labels. A sub-label has the colour of its
top-level name. A Label deleted frees its colour for the next one made.

**In `label_hue`, a row per top-level name.** The colour belongs to the name
and not to each Label under it, so neither `mailbox` nor `label_change` has
it: a Label Gmail has yet to make has no row in the one, and leaves the other
once sent. The rows follow each `LIST` and each change of Labels. Names are
compared without case, in any script.

**Grey until given.** A Label the server has not listed is grey rather than
in a colour it may lose: one new to Postal, one only typed, and for good one
hidden from IMAP in Gmail's settings. A Cache rebuilt from nothing gives the
colours anew, as IMAP does not tell Gmail's own.

**A palette of its own**, twelve colours that differ in lightness as well as
hue, searched for the largest least distance in OKLab between two tints, on
dark and light terminals: over twice that of the Avatars' hues. Each is the
furthest from those before it, so an Account with few Labels has the most
distinct ones. The tint takes 45% of the colour, not an Avatar's 28%. The
order is frozen, as the Cache holds places in it.

## Considered options

- **The hash, moved to a free colour when taken.** Nothing to store, but a
  new Label could change the colour of an old one.
