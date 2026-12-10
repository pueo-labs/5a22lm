; Rotate pairs at one position. Keep both products wide until the single
; Q14 rounding, as in the scalar RoPE bench. DBR selects the LUT bank.
RP_C = $00a8
RP_S = $00aa
RP_LOW = $00ac
RP_HIGH = $00ae
RP_TABLE = $00b0
RP_SAT = $0ec0

.proc negate_product
    .a16
    lda a:RS_PROD
    eor #$ffff
    clc
    adc #1
    sta a:RS_PROD
    lda a:RS_TOP
    eor #$ffff
    adc #0
    sta a:RS_TOP
    rts
.endproc

.proc rope_product
    .a16
    jsr signed_magnitude_product
    lda a:RS_SIGN
    beq @positive
    jsr negate_product
@positive:
    rts
.endproc

.proc rope_round
    .a16
    clc
    lda a:RS_PROD
    adc a:RP_LOW
    sta a:RS_PROD
    lda a:RS_TOP
    adc a:RP_HIGH
    sta a:RS_TOP
    stz a:RS_SIGN
    bpl @ready
    inc a:RS_SIGN
    jsr negate_product
@ready:
    lda #14
    sta a:RS_SHIFT
    jmp scale_round
.endproc

.macro rotate_heads input, output, size
.local pair, finish
    ldx #0
pair:
    txa
    and #15
    lsr a
    clc
    adc a:RP_TABLE
    tay
    lda NL_ADDR+5632,y
    sta a:RP_C
    lda NL_ADDR+9728,y
    sta a:RP_S
    sta a:RS_MUL
    lda a:input+2,x
    jsr rope_product
    jsr negate_product
    lda a:RS_PROD
    sta a:RP_LOW
    lda a:RS_TOP
    sta a:RP_HIGH
    lda a:RP_C
    sta a:RS_MUL
    lda a:input,x
    jsr rope_product
    jsr rope_round
    sta a:output,x
    lda a:RP_S
    sta a:RS_MUL
    lda a:input,x
    jsr rope_product
    lda a:RS_PROD
    sta a:RP_LOW
    lda a:RS_TOP
    sta a:RP_HIGH
    lda a:RP_C
    sta a:RS_MUL
    lda a:input+2,x
    jsr rope_product
    jsr rope_round
    sta a:output+2,x
    inx
    inx
    inx
    inx
    cpx #size
    beq finish
    jmp pair
finish:
.endmacro

.proc rotate_qk
    .a8
    .i16
    ; All four position-zero coefficients are exactly (16384, 0).
    cpy #0
    bne @rotate
    rep #$20
    .a16
    stz a:RP_SAT
    ldx #0
@copy_k:
    lda a:$0d00,x
    sta a:$0e80,x
    inx
    inx
    cpx #64
    bne @copy_k
    ldx #0
@copy_q:
    lda a:$0900,x
    sta a:$0e00,x
    inx
    inx
    cpx #128
    bne @copy_q
    sep #$20
    .a8
    phk
    plb
    rts
@rotate:
    lda #NL_BANK
    pha
    plb
    rep #$20
    .a16
    lda a:RS_SAT
    pha
    stz a:RS_SAT
    tya
    asl a
    asl a
    asl a
    sta a:RP_TABLE
    rotate_heads $0900, $0e00, 128
    rotate_heads $0d00, $0e80, 64
    lda a:RS_SAT
    sta a:RP_SAT
    pla
    sta a:RS_SAT
    sep #$20
    .a8
    phk
    plb
    rts
.endproc

; All three conversions use the same quantizer as RMSNorm. Preserve the
; normalized input and the rotary outputs for the layer trace.
.macro pack_head input, lanes, bits, dest
.local scan, next, copy
    .a16
    .i16
    stz a:N_PEAK
    ldx #0
scan:
    lda a:input,x
    sta a:N_TMP,x
    jsr norm_magnitude
    cmp a:N_PEAK
    bcc next
    sta a:N_PEAK
next:
    inx
    inx
    cpx #(lanes*2)
    bne scan
    lda #(lanes*2)
    sta a:N_LIMIT
    lda #bits
    sta a:N_QBITS
    jsr quantize_words
    ldx #0
copy:
    lda a:PACK_TMP,x
    sta a:dest,x
    inx
    inx
    cpx #lanes
    bne copy
    lda a:PACK_E
    xba
    ora a:PACK_M
    sta a:dest+lanes
.endmacro

.proc pack_attention
    rep #$20
    .a16
    .i16
    pack_head $0e00, 64, 9, $1000
    pack_head $0e80, 32, 9, $1100
    pack_head $0d40, 32, 11, $1122
    sep #$20
    .a8
    phk
    plb
    rts
.endproc
