; Scratch windows for the 172-lane SwiGLU block, all in the low mirror.
FF_H1 = $1800
FF_H3 = $1960
FF_RAW = $1b00
FF_GATE = $1d10
FF_END = $1e80
FF_PACK = $1510
FF_NORM = $0600
FF_EXP = $00c4
FF_LUT = $00c6
FF_VAL = $00c8
FF_SAT = $0650
.assert FF_H1+344 <= FF_H3 && FF_H3+344 <= FF_RAW, error, "FF intermediates overlap"
.assert FF_RAW+516 <= FF_GATE && FF_GATE+344 <= FF_END, error, "FF row storage overlaps"
.assert FF_END+128 <= $2000, error, "layer scratch exceeds WRAM mirror"

.proc swiglu_full
    rep #$20
    .a16
    .i16
    stz a:N_PEAK
    ldx #0
@peak:
    lda a:FF_H1,x
    jsr norm_magnitude
    cmp a:N_PEAK
    bcc @next
    sta a:N_PEAK
@next:
    inx
    inx
    cpx #344
    bne @peak
    lda #4
    sta a:FF_EXP
    lda a:N_PEAK
    lsr a
    lsr a
    lsr a
    lsr a
@shift:
    cmp #128
    bcc @ready
    lsr a
    inc a:FF_EXP
    bra @shift
@ready:
    lda a:FF_EXP
    sec
    sbc #4
    xba
    sta a:FF_LUT
    sep #$20
    .a8
    lda #NL_BANK
    pha
    plb
    rep #$20
    .a16
    ldx #0
@lane:
    lda a:FF_EXP
    sta a:N_SHIFT
    lda a:FF_H1,x
    jsr norm_shift
    cmp #$ff80
    bcs @index
    cmp #128
    bcc @index
    cmp #$8000
    bcc @pos
    lda #$ff80
    bra @index
@pos:
    lda #127
@index:
    and #255
    clc
    adc a:FF_LUT
    tay
    sep #$20
    .a8
    lda NL_ADDR+3584,y
    rep #$20
    .a16
    and #255
    sta a:RS_MUL
    lda #8
    sta a:RS_SHIFT
    lda a:FF_H1,x
    jsr norm_product
    sta a:FF_VAL
    lda a:FF_H3,x
    sta a:RS_MUL
    lda #11
    sta a:RS_SHIFT
    lda a:FF_VAL
    jsr norm_product
    sta a:FF_GATE,x
    inx
    inx
    cpx #344
    bne @lane
    sep #$20
    .a8
    phk
    plb
    rts
.endproc

.proc finish_bos_layer
    rep #$20
    .a16
    .i16
    ; Preserve Q input/scale evidence while reusing normalization scratch.
    ldx #0
@save:
    lda a:N_INPUT,x
    sta a:FF_NORM,x
    inx
    inx
    cpx #64
    bne @save
    lda a:N_M
    sta a:FF_NORM+64
    lda a:N_E
    sta a:FF_NORM+66
    lda a:N_SAT
    sta a:FF_NORM+68
    lda a:RS_SAT
    pha
    lda #BOS_RES
    sta a:N_SOURCE
    lda #128
    sta a:N_GAIN_OFFSET
    sep #$20
    .a8
    jsr rms64
    rep #$20
    .a16
    stz a:RS_SAT
    sep #$20
    .a8
    projection W1_ADDR, N_INPUT, 64, FF_RAW, W1_BANK, 172
    scale_rows FF_RAW, FF_H1, S1_ADDR, S1_BANK, N_M, N_E, 11, 172, 1
    projection W3_ADDR, N_INPUT, 64, FF_RAW, W3_BANK, 172
    scale_rows FF_RAW, FF_H3, S3_ADDR, S3_BANK, N_M, N_E, 11, 172, 1
    jsr swiglu_full
    rep #$20
    .a16
    lda a:RS_SAT
    sta a:FF_SAT
    pack_head FF_GATE, 172, 11, FF_PACK
    pla
    sta a:RS_SAT
    sep #$20
    .a8
    projection W2_ADDR, FF_PACK, 172, $04c0, W2_BANK, 64
    scale_rows $04c0, $0980, S2_ADDR, S2_BANK, PACK_M, PACK_E, 11, 64, 1
    add_residual BOS_RES, $0980, FF_END, FF_SAT+2
    ; The generic trace verifier reads the original attention normalization.
    rep #$20
    .a16
    ldx #0
@restore:
    lda a:FF_NORM,x
    sta a:N_INPUT,x
    inx
    inx
    cpx #64
    bne @restore
    lda a:FF_NORM+64
    sta a:N_M
    lda a:FF_NORM+66
    sta a:N_E
    lda a:FF_NORM+68
    sta a:N_SAT
    sep #$20
    .a8
    rts
.endproc
