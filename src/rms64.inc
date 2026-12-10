; Full-width attention RMSNorm, using the same fixed-point steps as rms_one.
; EMB_OUT is 64 signed Q11 words. N_INPUT is the resulting signed byte vector.
N_PEAK  = $0098
N_SHIFT = $009a
N_SUM   = $009c
N_HIGH  = $009e
N_R     = $00a0
N_M     = $00a2
N_E     = $00a4
N_GAIN  = $00a6
N_TMP   = $0b00
N_INPUT = $0b80
N_SAT   = $0bc0

.proc norm_magnitude
    .a16
    stz a:RS_SIGN
    cmp #$8000
    bcc @done
    inc a:RS_SIGN
    eor #$ffff
    inc a
@done:
    rts
.endproc

; Round a signed word using the current shared shift.
.proc norm_shift
    .a16
    jsr norm_magnitude
    sta a:RS_PROD
    stz a:RS_TOP
    lda a:N_SHIFT
    sta a:RS_SHIFT
    jmp scale_round
.endproc

; Signed A times signed RS_MUL, then round by RS_SHIFT.
.proc norm_product
    .a16
    jsr norm_magnitude
    sta a:RS_LOW
    stz a:RS_HIGH
    lda a:RS_MUL
    bpl @multiply
    eor #$ffff
    inc a
    sta a:RS_MUL
    lda a:RS_SIGN
    eor #1
    sta a:RS_SIGN
@multiply:
    jsr scale_multiply
    jmp scale_round
.endproc

.proc clamp_byte
    .a16
    cmp #128
    bcc @done
    cmp #$ff81
    bcs @done
    cmp #$8000
    bcs @negative
    lda #127
    rts
@negative:
    lda #$ff81
@done:
    rts
.endproc

.proc rms64
    .a8
    .i16
    lda #NL_BANK
    pha
    plb
    rep #$20
    .a16
    stz a:RS_SAT
    stz a:N_PEAK
    stz a:N_SUM
    stz a:N_HIGH
    stz a:N_SHIFT
    ldx #0
@peak:
    lda a:EMB_OUT,x
    jsr norm_magnitude
    cmp a:N_PEAK
    bcc @next
    sta a:N_PEAK
@next:
    inx
    inx
    cpx #128
    bne @peak
    lda a:N_PEAK
    bne @reduce
    jmp @zero
@reduce:
    cmp #128
    bcc @raise
    lsr a
    inc a:N_SHIFT
    bra @reduce
@raise:
    cmp #64
    bcs @square
    asl a
    dec a:N_SHIFT
    bra @raise
@square:
    ldx #0
@lane:
    lda a:EMB_OUT,x
    jsr norm_shift
    jsr clamp_byte
    sta a:N_TMP,x
    jsr norm_magnitude
    asl a
    tay
    lda NL_ADDR,y
    clc
    adc a:N_SUM
    sta a:N_SUM
    bcc @more
    inc a:N_HIGH
@more:
    inx
    inx
    cpx #128
    bne @lane
    ; Normalize the 32-bit sum in base four, keeping its signed exponent.
    stz a:N_SHIFT
    lda a:N_SUM
    ora a:N_HIGH
    bne @range
    jmp @zero
@range:
    lda a:N_HIGH
    bne @divide
    lda a:N_SUM
    cmp #1024
    bcc @small
@divide:
    ldy #2
@half:
    lda a:N_HIGH
    lsr a
    sta a:N_HIGH
    lda a:N_SUM
    ror a
    sta a:N_SUM
    dey
    bne @half
    inc a:N_SHIFT
    bra @range
@small:
    cmp #256
    bcs @lookup
    asl a
    asl a
    dec a:N_SHIFT
    bra @small
@lookup:
    ; rsqrt starts at byte 512 and its first index is m - 256.
    asl a
    tay
    lda NL_ADDR,y
    sta a:N_R
    inc a:N_SHIFT
    sep #$20
    .a8
    lda #NG_BANK
    pha
    plb
    rep #$20
    .a16
    stz a:N_PEAK
    ldx #0
@gains:
    lda a:N_SHIFT
    sta a:RS_SHIFT
    lda a:N_R
    sta a:RS_MUL
    lda a:N_TMP,x
    jsr norm_product
    sta a:N_GAIN
    txa
    tay
    lda NG_ADDR,y
    sta a:RS_MUL
    lda #11
    sta a:RS_SHIFT
    lda a:N_GAIN
    jsr norm_product
    sta a:N_TMP,x
    jsr norm_magnitude
    cmp a:N_PEAK
    bcc @gain_next
    sta a:N_PEAK
@gain_next:
    inx
    inx
    cpx #128
    bne @gains
    lda a:N_PEAK
    beq @zero
    stz a:N_SHIFT
@down:
    cmp #256
    bcc @up
    lsr a
    inc a:N_SHIFT
    bra @down
@up:
    cmp #128
    bcs @recip
    asl a
    dec a:N_SHIFT
    bra @up
@recip:
    sec
    sbc #128
    asl a
    tay
    sep #$20
    .a8
    lda #NL_BANK
    pha
    plb
    rep #$20
    .a16
    lda NL_ADDR+13824,y
    sta a:N_R
    xba
    and #255
    sta a:N_M
    lda #18
    sec
    sbc a:N_SHIFT
    sta a:N_E
    ldx #0
@quant:
    lda a:N_TMP,x
    jsr norm_shift
    sta a:N_GAIN
    lda a:N_R
    and #255
    sta a:RS_MUL
    lda #8
    sta a:RS_SHIFT
    lda a:N_GAIN
    jsr norm_product
    jsr clamp_byte
    sta a:N_GAIN
    txa
    lsr a
    tay
    sep #$20
    .a8
    lda a:N_GAIN
    sta a:N_INPUT,y
    rep #$20
    .a16
    inx
    inx
    cpx #128
    bne @quant
    bra @done
@zero:
    stz a:N_M
    stz a:N_E
    ldx #0
    lda #0
@clear:
    sta a:N_INPUT,x
    inx
    inx
    cpx #64
    bne @clear
@done:
    lda a:RS_SAT
    sta a:N_SAT
    sep #$20
    .a8
    phk
    plb
    rts
.endproc
