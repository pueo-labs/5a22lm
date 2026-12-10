; Q9 log probability for one legal token against all 512 logits.
; A16/X16, D=0, DBR in the low WRAM mirror. Caller supplies LUT in DBR,
; 1024 bytes of temporary WRAM and the selected index times two in X.
; Input logits are preserved. Output is signed Q9 in A.
.proc phrase_logp
    .a16
    .i16
    stx a:$30
    ldx #0
    stz a:$32
@max:
    lda a:PHRASE_LOGITS,x
    eor #$8000
    cmp a:$32
    bcc :+
    sta a:$32
:
    inx
    inx
    cpx #1024
    bne @max
    ldx #0
@center:
    lda a:PHRASE_LOGITS,x
    eor #$8000
    sta a:$34
    lda a:$32
    sec
    sbc a:$34
    cmp #16384
    bcc :+
    lda #16384
:
    eor #$ffff
    inc a
    sta a:PHRASE_WORK,x
    inx
    inx
    cpx #1024
    bne @center
    ldx a:$30
    lda a:PHRASE_WORK,x
    sta a:$30
    lda #1024
    sta a:$36
@level:
    ldx #0
    stz a:$38
@pair:
    lda a:PHRASE_WORK,x
    sec
    sbc a:PHRASE_WORK+2,x
    bpl @first
    eor #$ffff
    inc a
    sta a:$34
    lda a:PHRASE_WORK+2,x
    bra @lookup
@first:
    sta a:$34
    lda a:PHRASE_WORK,x
@lookup:
    sta a:$3a
    lda a:$34
    clc
    adc #4
    lsr a
    lsr a
    and #$fffe
    cmp #890
    bcs @store
    tay
    lda a:phrase_correction,y
    clc
    adc a:$3a
    sta a:$3a
@store:
    ldy a:$38
    lda a:$3a
    sta a:PHRASE_WORK,y
    iny
    iny
    sty a:$38
    inx
    inx
    inx
    inx
    txa
    cmp a:$36
    bne @pair
    lda a:$36
    lsr a
    sta a:$36
    cmp #2
    bne @level
    lda a:$30
    sec
    sbc a:PHRASE_WORK
    cmp #.loword(-14147)
    bcs :+
    cmp #0
    beq :+
    lda #.loword(-14147)
:
    rts
.endproc
