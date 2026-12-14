# Builder evidence - issue #337 round 2 fix

Strip of drafts and cards: `max-h-[20%] shrink-0` replaced by content height that only shrinks and scrolls
(`min-h-0`). HTML from `dioxus_ssr` ChatBox + `app.css` in an iframe of the exact size (headless Chrome).

| Case | Box | Gop / Bo nhap | Cho phep / Tu choi | Input |
|---|---|---|---|---|
| typical draft + confirm card, 375x700 | 76..620 | 345..375 | 497..527 (strip ends 552) | 561..611 |
| typical, 1000x640 | 16..560 | 285..315 | 437..467 (strip ends 492) | 501..551 |
| worst (list, 3-line summary, error, undo, card), 375x700 | 76..620 | 363..393 (strip ends 502) | below strip, scrolls | 561..611 |
