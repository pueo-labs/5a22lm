; Y = token ID (0..511), DBR = code bank, A8/I16. Produce 64 Q11 words.
; The caller owns M7A/M7B. The weight row and both scales stay in ROM.
EMB_SHIFT = $0094
EMB_INDEX = $0096
EMB_OUT   = $0a00
EMB_SAT   = $0a80

.proc load_embedding
    .a8
    .i16
    lda #ES_BANK
    pha
    plb
    lda ES_ADDR,y
.ifdef TURTLE_LIVE
    ; The very first real model operand is about to enter the PPU. Record
    ; its mode and owner directly at the write boundary, preserving A/Y.
    pha
    lda f:$7e3688
    bne @checked
    lda f:$7e35c4              ; saved VIDEO_MODE at $3580+($74-$30)
    sta f:$7e3688
    cmp #1
    bne @conflict
    lda f:$7e35c2              ; saved DIVE
    sta f:$7e3689
    beq @checked
@conflict:
    jml f:$8f8006
@checked:
    pla
.endif
    sta MAC_A
    stz MAC_A
    lda ES_ADDR+512,y
    rep #$20
    .a16
    and #255
    sec
    sbc #11
    sta a:EMB_SHIFT
    tya
    asl a
    asl a
    asl a
    asl a
    asl a
    asl a
    sta a:EMB_INDEX
    lda a:RS_SAT
    pha
    stz a:RS_SAT
    sep #$20
    .a8
    lda #EW_BANK
    pha
    plb
    ldx #0
@lane:
    ldy a:EMB_INDEX
    lda EW_ADDR,y
    sta MAC_B
    rep #$20
    .a16
    stz a:RS_SIGN
    lda PRODUCT_LOW
    bpl @magnitude
    inc a:RS_SIGN
    eor #$ffff
    inc a
@magnitude:
    sta a:RS_PROD
    stz a:RS_TOP
    lda a:EMB_SHIFT
    sta a:RS_SHIFT
    jsr scale_round
    sta a:EMB_OUT,x
    inc a:EMB_INDEX
    inx
    inx
    sep #$20
    .a8
    cpx #128
    bne @lane
    rep #$20
    .a16
    lda a:RS_SAT
    sta a:EMB_SAT
    pla
    sta a:RS_SAT
    sep #$20
    .a8
    phk
    plb
    rts
.endproc
