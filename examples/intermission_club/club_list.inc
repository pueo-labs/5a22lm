; Each room owns two 16-byte slots. Commit last, choose adjacent generation
; modulo 256. Saved IDs encode premise and room-local audience result.
SAVE=$700000
SLOT_STRIDE=16
SLOT_EXTENT=9
.pushseg
.segment "SAVE_LAYOUT"
.byte "T4SR",1,6
.faraddr SAVE
.word SLOT_STRIDE,SLOT_EXTENT
.byte 4
.ifdef CLUB_GAME
.ifdef CLUB_LONG
.byte "T4SR",1,8
.faraddr SAVE+64
.word 64,60
.else
.byte "T4SR",1,7
.faraddr SAVE+64
.word 64,33
.endif
.byte 4
.endif
.popseg
.proc read_list
    .a16
    stz a:HISTORY
    stz a:HISTORY+2
    stz a:GEN
    stz a:PAGE
    lda a:ROOM
    asl
    asl
    asl
    asl
    asl
    sta a:SLOT
    tax
    jsr valid
    bcc @second
    lda a:SLOT
    ora #SLOT_STRIDE
    tax
    jsr valid
    bcc @load
    lda f:SAVE+1,x
    sec
    ldx a:SLOT
    sbc f:SAVE+1,x
    and #255
    cmp #1
    bne @load
@second:
    lda a:SLOT
    ora #SLOT_STRIDE
    tax
    jsr valid
    bcc @done
    stx a:SLOT
@load:
    ldx a:SLOT
    lda f:SAVE+1,x
    and #255
    sta a:GEN
    lda f:SAVE+2,x
    sta a:HISTORY
    lda f:SAVE+4,x
    and #255
    sta a:HISTORY+2
@done:
.ifdef CLUB_GAME
    jsr read_token_page
.endif
    rts
valid:
    phx
    sep #$20
    .a8
    lda a:ROOM
    ora #$a4
    cmp f:SAVE,x
    bne @bad
    ldy #4
@byte:
    lda f:SAVE+1,x
    cpy #4
    beq @inverse
    cmp #5
    bcs @bad
@inverse:
    eor f:SAVE+5,x
    cmp #255
    bne @bad
    inx
    dey
    bne @byte
    plx
    rep #$20
    .a16
    sec
    rts
@bad:
    plx
    rep #$20
    .a16
    clc
    rts
.endproc
.proc write_list
    .a16
    lda a:SLOT
    eor #SLOT_STRIDE
    sta a:SLOT
    tax
    sep #$20
    .a8
    lda a:HISTORY+1
    sta a:HISTORY+2
    lda a:HISTORY
    sta a:HISTORY+1
    lda a:PREMISE
    asl
    ora a:HIT
    inc a
    sta a:HISTORY
    inc a:GEN
    lda #0
    sta a:TRACE_N
.ifdef CLUB_LONG
    sta a:TRACE_N+1
.endif
    jsr store
.ifdef CLUB_GAME
    jsr write_token_page
.endif
    inx
    lda a:GEN
    jsr store
    ldy #0
@facts:
    inx
    lda a:HISTORY,y
    jsr store
    iny
    cpy #3
    bne @facts
    inx
    lda a:GEN
    eor #255
    jsr store
    ldy #0
@inverses:
    inx
    lda a:HISTORY,y
    eor #255
    jsr store
    iny
    cpy #3
    bne @inverses
    ldx a:SLOT
    lda a:ROOM
    ora #$a4
    jsr store
    rep #$20
    .a16
    rts
store:
    sta f:SAVE,x
.ifdef TRACE_STORES
.ifdef CLUB_GAME
    jsr trace_token_store
.else
    phy
    ldy a:TRACE_N
    sta a:$0601,y
    txa
    sta a:$0600,y
    iny
    iny
    sty a:TRACE_N
    ply
.endif
.endif
    rts
.endproc
