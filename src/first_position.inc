; Preserve the canonical 68-byte layer record before recycling scratch.
.ifndef SEQUENCE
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
.endif
.ifdef SEQUENCE
    inc a:$0004
.else
    lda #(FIRST_LAYER+1)
    sta a:$0004
.endif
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
.ifdef SEQUENCE
    rep #$20
    .a16
    ; Preserve the decision at each position before the next classifier.
    lda a:SEQ_POS
    asl a
    sta a:$1c0e
    asl a
    clc
    adc a:$1c0e
    tax
    lda a:$1c04
    sta f:$7e2000,x
    lda a:$1c0a
    sta f:$7e2002,x
    lda a:$1c0c
    sta f:$7e2004,x
    lda a:SEQ_POS
    asl a
    tax
    lda a:$1c00
    sta a:SEQ_IDS,x
    sta a:SEQ_TOKEN
    inc a:SEQ_POS
    inc a:$0004
    lda a:SEQ_POS
    cmp #SEQ_COUNT
    sep #$20
    .a8
    beq @seq_done
    .ifdef FASTPATH
        jml f:$808000
    .else
        jml f:$008000
    .endif
@seq_done:
.endif
.endif
