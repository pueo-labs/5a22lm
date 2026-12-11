; Banked projection rescale. D selects WRAM or PPU, X and Y are 16-bit, DBR is the
; active scale bank. Absolute scratch is in the low WRAM mirror.
RS_LOW   = $0080
RS_HIGH  = $0082
RS_MUL   = $0084
RS_PROD  = $0086
RS_TOP   = $0088
RS_SIGN  = $008a
RS_SHIFT = $008c
RS_ROW   = $008e
RS_RAW   = $0090
RS_SAT   = $0092

; Shift-and-add a nonnegative 32-bit magnitude by an unsigned byte.
; For the stock row widths the product fits in 32 bits.
.proc scale_multiply
    .a16
    .i16
    stz a:RS_PROD
    stz a:RS_TOP
@bit:
    lda a:RS_MUL
    beq @done
    lsr a
    sta a:RS_MUL
    bcc @shift
    clc
    lda a:RS_PROD
    adc a:RS_LOW
    sta a:RS_PROD
    lda a:RS_TOP
    adc a:RS_HIGH
    sta a:RS_TOP
@shift:
    lda a:RS_LOW
    asl a
    sta a:RS_LOW
    lda a:RS_HIGH
    rol a
    sta a:RS_HIGH
    bra @bit
@done:
    rts
.endproc

; A 32-bit magnitude times a power of two, rounded on the magnitude.
; Return signed, clamped i16 in A and count each clamped result.
.proc scale_round
    .a16
    .i16
.ifdef TURTLE_LIVE
    ; Fixed-point normalization and activation passes may run many lanes
    ; between matrix rows. Poll at their common scalar rounding boundary.
    check_edit
    rep #$20
    .a16
.endif
    lda a:RS_PROD
    ora a:RS_TOP
    bne @nonzero
    rts
@nonzero:
    lda a:RS_SHIFT
    beq @clamp
    bmi @left
    cmp #33
    bcc @right
    lda #0
    rts
@right:
    tay
@divide:
    lda a:RS_TOP
    lsr a
    sta a:RS_TOP
    lda a:RS_PROD
    ror a
    sta a:RS_PROD
    dey
    bne @divide
    bcc @clamp
    inc a:RS_PROD
    bne @clamp
    inc a:RS_TOP
    bra @clamp
@left:
    lda a:RS_TOP
    bne @sat
    lda a:RS_PROD
    bmi @sat
    asl a
    sta a:RS_PROD
    inc a:RS_SHIFT
    bne @left
@clamp:
    lda a:RS_TOP
    bne @sat
    lda a:RS_SIGN
    beq @positive
    lda a:RS_PROD
    cmp #$8001
    bcs @sat
    eor #$ffff
    inc a
    rts
@positive:
    lda a:RS_PROD
    bpl @return
@sat:
    inc a:RS_SAT
    lda a:RS_SIGN
    beq @max
    lda #$8000
    rts
@max:
    lda #$7fff
@return:
    rts
.endproc

.macro scale_rows raw, output, scales, scale_bank, xm, xe, out_q, rows, attention_input
    scale_selected_rows raw, output, scales, scale_bank, xm, xe, out_q, rows, attention_input, 0
.endmacro

.macro scale_selected_rows raw, output, scales, scale_bank, xm, xe, out_q, rows, attention_input, indexed
.local row, unsigned, signlow, signhigh, magnitude
    .a8
    .i16
    lda #scale_bank
    pha
    plb
    rep #$20
    .a16
    stz a:RS_ROW
    stz a:RS_RAW
row:
    ldx a:RS_ROW
.if indexed
    txa
    asl a
    tax
    lda f:STATION_ROW_IDS,x
    tax
.endif
    sep #$20
    .a8
    ; M7B is signed. For m_w >= 128 add m_x * 256 to its product.
.if .defined(FROM_TOKEN) && attention_input
    lda a:xm
.else
    lda #xm
.endif
    sta MAC_A
    stz MAC_A
    lda scales,x
    sta MAC_B
    rep #$20
    .a16
    lda PRODUCT_LOW
    bpl unsigned
    clc
.if .defined(FROM_TOKEN) && attention_input
    sta a:RS_LOW
    lda a:xm
    xba
    adc a:RS_LOW
.else
    adc #(xm*256)
.endif
unsigned:
    clc
    adc #128
    xba
    and #255
    sta a:RS_MUL
    sep #$20
    .a8
.if indexed
    lda scales+512,x
.else
    lda scales+rows,x
.endif
    rep #$20
    .a16
    and #255
    clc
.if .defined(FROM_TOKEN) && attention_input
    adc a:xe
.else
    adc #xe
.endif
    sec
    sbc #(8+out_q)
    sta a:RS_SHIFT
    ldx a:RS_RAW
    lda raw,x
    sta a:RS_LOW
    lda raw+2,x
    and #255
    cmp #128
    bcc signlow
    ora #$ff00
signlow:
    ldy a:RS_LOW
    bpl signhigh
    dec a
signhigh:
    sta a:RS_HIGH
    stz a:RS_SIGN
    cmp #$8000
    bcc magnitude
    inc a:RS_SIGN
    lda a:RS_LOW
    eor #$ffff
    clc
    adc #1
    sta a:RS_LOW
    lda a:RS_HIGH
    eor #$ffff
    adc #0
    sta a:RS_HIGH
magnitude:
    jsr scale_multiply
    jsr scale_round
    ldx a:RS_ROW
    tay
    txa
    asl a
    tax
    tya
    sta output,x
    inc a:RS_RAW
    inc a:RS_RAW
    inc a:RS_RAW
    inc a:RS_ROW
    lda a:RS_ROW
    cmp #rows
    beq :+
    jmp row
:
    sep #$20
    .a8
    phk
    plb
.endmacro
