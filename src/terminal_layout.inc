; The editor and classifier share the selected profile.
TERMINAL_DECODE_MODE = $7e33e8

.ifdef WIDE_DRAFT
; Live editor with at least eleven compiled positions. The draft remains in
; the low WRAM mirror across edit/cancel. Token IDs live beyond the five
; inspector counters and before the scene work area at $7e3300.
DRAFT_CAP = 8
DRAFT_IDS = $7e3240
.assert $1f72+DRAFT_CAP <= $1f80, error, "draft overlaps embedding"
.assert DRAFT_IDS >= $7e321a && DRAFT_IDS+2*(DRAFT_CAP+2) <= $7e3300, error, "draft IDs overlap terminal state"
.endif
