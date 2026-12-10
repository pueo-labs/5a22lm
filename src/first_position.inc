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
.ifdef TOOL_ONLY
    projection agent_weights, N_INPUT, 64, $1100, TOOL_BANK, 5
    scale_rows $1100, $1800, agent_scales, TOOL_BANK, N_M, N_E, 9, 5, 1
    rep #$20
    .a16
.else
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
.endif
    ; Compare only the five legal first-token rows. A tie keeps the first
    ; tool and records a zero gap so the caller can request phrase scoring.
    stz a:$1c04
    stz a:$1c06
    stz a:$1c08
    ldx #0
@tool:
    lda tool_rows,x
    tay
    lda a:$1800,y
    eor #$8000
    cmp a:$1c06
    bcc @runner
    beq @runner
    ldy a:$1c06
    sty a:$1c08
    sta a:$1c06
    txa
    lsr a
    sta a:$1c04
    bra @advance
@runner:
    cmp a:$1c08
    bcc @advance
    sta a:$1c08
@advance:
    inx
    inx
    cpx #10
    bne @tool
    lda a:$1c06
    sec
    sbc a:$1c08
    sta a:$1c0a
    cmp #256
    lda #0
    rol a
    sta a:$1c0c
    sep #$20
    .a8
.endif
