; Position-major 68-byte records for one layer, resident in WRAM bank $7E.
; Cache pointers here occupy $F0-$F5, outside the scalar attention scratch.
.ifndef SEQUENCE
.proc stage_cache
    rep #$30
    .a16
    .i16
    lda cache_count
    sta a:$0056
    asl a
    asl a
    sta a:$00f0
    asl a
    asl a
    asl a
    asl a
    clc
    adc a:$00f0
    sta a:$00f0
    ldx #0
@copy:
    lda cache_records,x
    sta f:$7e4000,x
    inx
    inx
    txa
    cmp a:$00f0
    bne @copy
    rts
.endproc

.endif

.proc load_replay_query
    rep #$30
    .a16
    .i16
    lda cache_head
    and #7
    asl a
    asl a
    asl a
    tax
    and #$30
    lsr a
    sta a:$00f2
    stz a:$00f0
    ldy #0
    sep #$20
    .a8
@lane:
    lda cache_query,x
    sta a:$00a0,y
    inx
    iny
    cpy #8
    bne @lane
    lda cache_query+64
    sta a:$00a8
    lda cache_query+65
    sta a:$00a9
    rts
.endproc

.proc load_replay_slot
    rep #$30
    .a16
    .i16
    lda a:$001a
    asl a
    asl a
    asl a
    tay
.ifdef SINK_RING64
    ; Softmax vectors stay chronological while physical recent slots wrap.
    lda a:$001a
    cmp #RING_SINKS
    bcc @offset
    lda a:SEQ_POS
    cmp #RING_SLOTS
    bcc @linear
    sec
    sbc #(RING_SLOTS-1)
    clc
    adc a:$001a
    sec
    sbc #RING_SINKS
    and #(RING_RECENT-1)
    clc
    adc #RING_SINKS
    bra @offset
@linear:
    lda a:$001a
@offset:
    asl a
    asl a
    sta a:$00f0
    asl a
    asl a
    asl a
    asl a
    clc
    adc a:$00f0
    sta a:$00f0
.endif
    lda a:$00f0
    clc
    adc a:$00f2
    tax
    sep #$20
    .a8
.ifdef SEQUENCE
    .repeat 8, lane
        lda f:CACHE_BASE+lane,x
        sta a:$00b0+lane
        lda f:CACHE_BASE+34+lane,x
        sta a:$0700+lane,y
    .endrepeat
    ldx a:$00f0
    lda f:CACHE_BASE+32,x
    sta a:$00b8
    lda f:CACHE_BASE+33,x
    sta a:$00b9
    ldy a:$001a
    lda f:CACHE_BASE+66,x
    sta a:$0f00,y
    lda f:CACHE_BASE+67,x
    sta a:$1000,y
.else
    lda #$7e
    pha
    plb
    .repeat 8, lane
        lda a:$4000+lane,x
        sta a:$00b0+lane
        lda a:$4022+lane,x
        sta a:$0700+lane,y
    .endrepeat
    ldx a:$00f0
    lda a:$4020,x
    sta a:$00b8
    lda a:$4021,x
    sta a:$00b9
    ldy a:$001a
    lda a:$4042,x
    sta a:$0f00,y
    lda a:$4043,x
    sta a:$1000,y
    phk
    plb
.endif
    rep #$20
    .a16
    txa
    clc
    adc #68
    sta a:$00f0
    sep #$20
    .a8
    rts
.endproc
