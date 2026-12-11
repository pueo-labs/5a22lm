; Opt-in full-layer placement study. Both heads' intermediate results must
; survive in stock WRAM at the same time. The reference still runs serially.
PAIR_LEFT  = $7fd600
PAIR_RIGHT = PAIR_LEFT+512
PAIR_SCALE = PAIR_RIGHT+512
PAIR_ACC   = PAIR_SCALE+512
PAIR_END   = PAIR_ACC+64
PAIR_RECEIPTS = PAIR_END
.assert $7fcc00+256*5*2 <= PAIR_LEFT, error, "paired rows overlap long layer CRCs"
.assert PAIR_END-PAIR_LEFT = 1600 && PAIR_RECEIPTS+40 <= $7fe000, error, "paired work overlaps museum restore"
.assert .bankbyte(PAIR_LEFT) = .bankbyte(PAIR_RECEIPTS+39), error, "paired workspace crosses bank"

.proc capture_pair_head
    rep #$30
    .a16
    .i16
    ; The serial zero-V shortcut emits zero lanes without touching its
    ; accumulator array. Materialize its mathematical zero for this trace.
    lda a:$00c0
    and #$ff
    cmp #255
    bne @have_acc
    lda #0
    ldx #30
@zero_acc:
    sta a:$1400,x
    dex
    dex
    bpl @zero_acc
@have_acc:
    lda a:SEQ_HEAD
    and #1
    bne @right
    ldx #1600
    lda #$a55a
@reset:
    dex
    dex
    sta f:PAIR_LEFT,x
    bne @reset
    ldx #0
    ldy a:$0056
@left_scores:
    lda a:$0200,x
    sta f:PAIR_LEFT,x
    inx
    inx
    dey
    bne @left_scores
    ldx #0
    ldy #0
@scales:
    sep #$20
    .a8
    lda a:$0f00,y
    sta f:PAIR_SCALE,x
    inx
    lda a:$1000,y
    sta f:PAIR_SCALE,x
    inx
    iny
    cpy a:$0056
    bne @scales
    rep #$20
    .a16
    ldx #30
@left_acc:
    lda a:$1400,x
    sta f:PAIR_ACC,x
    dex
    dex
    bpl @left_acc
    rts
@right:
    ldx #0
    ldy a:$0056
@right_scores:
    lda a:$0200,x
    sta f:PAIR_RIGHT,x
    inx
    inx
    dey
    bne @right_scores
    ldx #30
@right_acc:
    lda a:$1400,x
    sta f:PAIR_ACC+32,x
    dex
    dex
    bpl @right_acc
    ; Each pair publishes its own checksum, including unused canary words.
    lda a:SEQ_CRC
    pha
    lda #$ffff
    sta a:SEQ_CRC
    ldx #0
@digest:
    lda f:PAIR_LEFT,x
    jsr sequence_crc_byte
    inx
    cpx #1600
    bne @digest
    lda a:SEQ_HEAD
    dec a
    tax
    lda a:SEQ_CRC
    sta f:PAIR_RECEIPTS+8*FIRST_LAYER,x
    pla
    sta a:SEQ_CRC
    rts
.endproc
