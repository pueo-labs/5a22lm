; One causal key at position zero gets probability 255. Each pair of
; query heads uses one eight-lane value head. Keep both rounds from av_pw.
BOS_WEIGHT = $00ba
BOS_SHIFT  = $00bc
BOS_OFFSET = $00be
BOS_MIX    = $1180
BOS_PACK   = $1200
BOS_RAW    = $1300
BOS_WO     = $1400
BOS_RES    = $1480
BOS_CLAMPS = $1500

.proc mix_first_position
    rep #$20
    .a16
    .i16
    lda a:$1142
    and #255
    ; round(255*m/256) = m - (m > 128).
    cmp #129
    bcc @mantissa
    dec a
@mantissa:
    sta a:BOS_WEIGHT
    lda a:$1142
    xba
    and #255
    sec
    sbc #11
    sta a:BOS_SHIFT
    stz a:RS_SAT
    ldx #0
    ldy #0
@lane:
    sty a:BOS_OFFSET
    sep #$20
    .a8
    lda a:$1122,x
    rep #$20
    .a16
    and #255
    cmp #128
    bcc @signed
    ora #$ff00
@signed:
    pha
    lda a:BOS_WEIGHT
    sta a:RS_MUL
    lda a:BOS_SHIFT
    sta a:RS_SHIFT
    pla
    jsr norm_product
    ldy a:BOS_OFFSET
    sta a:BOS_MIX,y
    sta a:BOS_MIX+16,y
    iny
    iny
    inx
    txa
    and #7
    bne @lane
    tya
    clc
    adc #16
    tay
    cpx #32
    bne @lane
    lda a:RS_SAT
    ; Each calculated lane supplies two query heads.
    asl a
    sta a:BOS_CLAMPS
    pack_head BOS_MIX, 64, 11, BOS_PACK
    sep #$20
    .a8
    phk
    plb
    rts
.endproc

.macro add_residual input, addition, output, count
.local lane, store, min, tally
    rep #$20
    .a16
    .i16
    stz a:count
    ldx #0
lane:
    lda a:input,x
    clc
    adc a:addition,x
    bvc store
    bpl min
    lda #$7fff
    bra tally
min:
    lda #$8000
tally:
    inc a:count
store:
    sta a:output,x
    inx
    inx
    cpx #128
    bne lane
    sep #$20
    .a8
 .endmacro
