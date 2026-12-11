; Called after normalization and all 512 classifier rows. Select a legal
; word from the native logits. Ties keep the first token in ROM order.
.macro scene_word delta
.ifdef CLUB_GAME
    lda f:$7e3640+delta,x
.else
    lda live_vocab+delta,x
.endif
.endmacro
.proc live_choose
    .a16
    .i16
    phb
    phk
    plb
    lda a:$1f46
    inc a
    cmp a:$1f4e
    bcc @leave
    ldx #0
    cmp a:$1f4e
    beq @read
    ldx #4
@read:
    scene_word 0
    asl
    tay
    lda a:$1800,y
    sta f:$7e3530,x
    eor #$8000
    sta a:$1c02
    scene_word 2
    asl
    tay
    lda a:$1800,y
    sta f:$7e3532,x
    eor #$8000
    cmp a:$1c02
    beq @first
    bcc @first
    scene_word 2
    bra @emit
@first:
    scene_word 0
@emit:
    sta a:$1c00
    pha
    txa
    lsr
    tax
    pla
    sta f:LIVE_IDS,x
@leave:
    plb
    rtl
.endproc
