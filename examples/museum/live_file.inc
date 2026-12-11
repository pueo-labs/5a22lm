; Original 8-byte authored records stay at $70:0000. The live edition
; writes version 2 at $70:0010, retaining a complete previous generation.
V2_BASE = $700010
V2_STRIDE = 64
V2_BYTES = 49
V2_MAGIC = $cb
V2_BUF = $1500
V2_SLOT = $1540
V2_CRC = $1542
FILE_PAIR = $1544
FILE_TAB = $1550
FILE_IDS = $1546
VISIT_PAIR = $7e35e0
VISIT_IDS = $7e35e2

.proc v2_crc
    .a16
    .i16
    lda #$ffff
    sta a:V2_CRC
    ldx #1
@byte:
    lda a:V2_BUF,x
    and #255
    xba
    eor a:V2_CRC
    ldy #8
@bit:
    asl
    bcc :+
    eor #$1021
:
    dey
    bne @bit
    sta a:V2_CRC
    inx
    cpx #47
    bne @byte
    rts
.endproc

.proc valid_live_file
    .a16
    .i16
    ldx a:V2_SLOT
    lda f:V2_BASE,x
    cmp #$0200+V2_MAGIC
    beq :+
    clc
    rts
:
    ldy #0
@copy:
    lda f:V2_BASE,x
    sta a:V2_BUF,y
    inx
    iny
    cpy #V2_BYTES-1
    bne @copy
    jsr v2_crc
    cmp a:V2_BUF+47
    bne @bad
    ; Policy 1 uses deterministic argmax, no seed. A foreign table pack,
    ; policy, or unsupported token combination cannot become screen text.
    lda a:V2_BUF+10
    cmp #1
    bne @bad
    lda a:V2_BUF+12
    ora a:V2_BUF+13
    bne @bad
    ldx #0
@identity:
    lda a:V2_BUF+15,x
    cmp model_identity,x
    bne @bad
    inx
    inx
    cpx #32
    bne @identity
    sep #$20
    .a8
    lda a:V2_BUF+3
    cmp #4
    bcc @bad8
    cmp #8
    bcs @bad8
    lda a:V2_BUF+4
    cmp #4
    bcs @bad8
    cmp #2
    bcc @pair
    dec a
    jsr valid_pair
    bcc @bad8
@pair:
    lda a:V2_BUF+5
    jsr valid_pair
    bcc @bad8
    rep #$20
    .a16
    lda a:V2_BUF+5
    and #255
    bne @ids
    lda a:V2_BUF+6
    ora a:V2_BUF+8
    bne @bad
    bra @ok
@ids:
    lda a:V2_BUF+6
    cmp live_vocab
    beq :+
    cmp live_vocab+2
    bne @bad
:
    lda a:V2_BUF+8
    cmp live_vocab+4
    beq @ok
    cmp live_vocab+6
    bne @bad
@ok:
    sec
    rts
@bad8:
    rep #$20
    .a16
@bad:
    clc
    rts
.endproc

.proc valid_pair
    .a8
    beq @ok
    cmp #2
    beq @cuts
    cmp #1
    bne @bad
    lda a:V2_BUF+3
    and #5
    cmp #5
    rts
@cuts:
    lda a:V2_BUF+3
    and #6
    cmp #6
    rts
@ok:
    sec
    rts
@bad:
    clc
    rts
.endproc

.proc read_live_file
    .a16
    .i16
    jsr read_case
    stz a:FILE_PAIR
    stz a:V2_SLOT
    lda #$ffff
    sta a:CASE_ACTIVE
@scan:
    jsr valid_live_file
    bcc @next
    lda a:CASE_ACTIVE
    bmi @take
    lda a:CASE_SEQ
    inc a
    eor a:V2_BUF+2
    and #255
    bne @next
@take:
    lda a:V2_SLOT
    sta a:CASE_ACTIVE
    lda #1
    sta a:CASE_VALID
    lda a:V2_BUF+2
    and #255
    sta a:CASE_SEQ
    lda a:V2_BUF+3
    and #255
    sta a:CASE_SEEN
    lda a:V2_BUF+4
    and #255
    sta a:CASE_NOTE
    lda a:V2_BUF+5
    and #255
    sta a:FILE_PAIR
    lda a:V2_BUF+6
    sta a:FILE_IDS
    lda a:V2_BUF+8
    sta a:FILE_IDS+2
@next:
    lda a:V2_SLOT
    bne @done
    lda #V2_STRIDE
    sta a:V2_SLOT
    bra @scan
@done:
    rts
.endproc

.proc file_live_case
    .a16
    .i16
    jsr read_live_file
    lda a:CASE_ACTIVE
    bpl :+
    lda #V2_STRIDE
:
    eor #V2_STRIDE
    sta a:V2_SLOT
    lda #2
    sta a:V2_BUF+1
    lda a:CASE_SEQ
    inc a
    sta a:V2_BUF+2
    lda a:SEEN
    sta a:V2_BUF+3
    lda a:VISIT_NOTE
    sta a:V2_BUF+4
    lda f:VISIT_PAIR
    sta a:V2_BUF+5
    beq @empty
    lda f:VISIT_IDS
    sta a:V2_BUF+6
    lda f:VISIT_IDS+2
    sta a:V2_BUF+8
    bra @policy
@empty:
    stz a:V2_BUF+6
    stz a:V2_BUF+8
@policy:
    lda #1
    sta a:V2_BUF+10
    stz a:V2_BUF+12
    stz a:V2_BUF+13
    ldx #0
@identity:
    lda model_identity,x
    sta a:V2_BUF+15,x
    inx
    inx
    cpx #32
    bne @identity
    jsr v2_crc
    sta a:V2_BUF+47
    ldx a:V2_SLOT
    ldy #1
    sep #$20
    .a8
    lda #0
    sta f:V2_BASE,x
.ifdef LIVE_FILE_TRACE
    stz a:V2_TRACE_INDEX
    stz a:V2_TRACE_INDEX+1
    jsr trace_file
.endif
@store:
    inx
    lda a:V2_BUF,y
    sta f:V2_BASE,x
.ifdef LIVE_FILE_TRACE
    jsr trace_file
.endif
    iny
    cpy #V2_BYTES
    bne @store
    ldx a:V2_SLOT
    lda #V2_MAGIC
    sta f:V2_BASE,x
.ifdef LIVE_FILE_TRACE
    jsr trace_file
.endif
    rep #$20
    .a16
    jmp read_live_file
.endproc

.proc paint_live_file
    .a16
    .i16
    say 20, filed_live
    say 22, model_label
    lda a:FILE_IDS
    jsr live_subject
    lda a:FILE_IDS+2
    jsr live_verb
    lda a:FILE_PAIR
    jmp live_suffix
.endproc
file_tabs: .asciiz "X SWITCH NOTE  B CLOSE FILE"
filed_live: .asciiz "FILED LIVE CURATOR TURN"

.ifdef LIVE_FILE_TRACE
; Record the 144 battery bytes touched by either format after every
; production store. The harness cold-boots each distinct power-cut image.
V2_TRACE_INDEX = $154a
.proc trace_file
    .a8
    .i16
    pha
    phx
    phy
    rep #$20
    .a16
    ldx #0
    ldy a:V2_TRACE_INDEX
@byte:
    lda f:$700000,x
    phx
    tyx
    sta f:$7fe000,x
    plx
    inx
    inx
    iny
    iny
    cpx #144
    bne @byte
    sty a:V2_TRACE_INDEX
    sep #$20
    .a8
    ply
    plx
    pla
    rts
.endproc
.endif
