; Preserve the canonical 68-byte layer record before recycling scratch.
.if ::FIRST_LAYER < 2
CACHE_BASE = $7e4000 + FIRST_LAYER * 256 * 68
.else
CACHE_BASE = $7f0000 + (FIRST_LAYER - 2) * 256 * 68
.endif
    .assert .bankbyte(CACHE_BASE) = .bankbyte(CACHE_BASE + 256 * 68 - 1), error, "KV layer crosses bank"
    rep #$20
    .a16
    ldx #0
@record:
    lda a:$1100,x
    sta f:CACHE_BASE,x
    inx
    inx
    cpx #68
    bne @record
    sep #$20
    .a8
    lda #(FIRST_LAYER+1)
    sta a:$0004
.if ::FIRST_LAYER < 4
    jml f:NEXT_BANK * $10000 + $8000
.else
    rep #$20
    .a16
    lda #FF_END
    sta a:N_SOURCE
    lda #256
    sta a:N_GAIN_OFFSET
    sep #$20
    .a8
    jsr rms64
    projection EW_ADDR, N_INPUT, 64, $1100, EW_BANK, 512
    scale_rows $1100, $1800, ES_ADDR, ES_BANK, N_M, N_E, 9, 512, 1
    rep #$20
    .a16
    lda a:$1800
    eor #$8000
    sta a:$1c02
    stz a:$1c00
    ldx #2
@argmax:
    lda a:$1800,x
    eor #$8000
    cmp a:$1c02
    bcc @next
    beq @next
    sta a:$1c02
    txa
    lsr a
    sta a:$1c00
@next:
    inx
    inx
    cpx #1024
    bne @argmax
    sep #$20
    .a8
.endif
