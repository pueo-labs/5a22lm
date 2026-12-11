; Called after normalization and all 512 classifier rows. Select a legal
; word from the native logits. Ties keep the first token in ROM order.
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
    lda live_vocab,x
    asl
    tay
    lda a:$1800,y
    sta f:$7e3530,x
    eor #$8000
    sta a:$1c02
    lda live_vocab+2,x
    asl
    tay
    lda a:$1800,y
    sta f:$7e3532,x
    eor #$8000
    cmp a:$1c02
    beq @first
    bcc @first
    lda live_vocab+2,x
    bra @emit
@first:
    lda live_vocab,x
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
