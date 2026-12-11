; Each primary generation has its own optional pair of generated token IDs
; per set. The main record's commit publishes both its facts and this page.
TOKEN_HISTORY=$7e36a0
PAYLOAD=$7e36b0
READ_POS=$7e36d0
AUX_START=$0040
.proc archive_base
    .a16
    lda a:SLOT
    asl
    asl
    clc
    adc #AUX_START
    tax
    rts
.endproc
.proc read_token_page
    .a16
    lda #0
    ldx #10
@clear:
    sta f:TOKEN_HISTORY,x
    dex
    dex
    bpl @clear
.ifdef CLUB_LONG
    jsr clear_long_history
.endif
    jsr archive_base
    sep #$20
    .a8
    lda a:ROOM
    ora #$68
    cmp f:SAVE,x
    beq :+
    jmp @bad
:
    lda a:GEN
    cmp f:SAVE+1,x
    beq :+
    jmp @bad
:
    ldy #0
@facts:
    lda a:HISTORY,y
    cmp f:SAVE+2,x
    beq :+
    jmp @bad
:
    inx
    iny
    cpy #3
    bne @facts
    dex
    dex
    dex
    ldy #16
@checks:
    lda f:SAVE+1,x
    eor f:SAVE+17,x
    cmp #255
    bne @bad
    inx
    dey
    bne @checks
    rep #$20
    .a16
    jsr archive_base
    ldy #0
@word:
    lda f:SAVE+5,x
    phx
    tyx
    sta f:TOKEN_HISTORY,x
    plx
    inx
    inx
    iny
    iny
    cpy #12
    bne @word
    ; Never use a stored ID outside the exact sealed two-word vocabulary.
    ldy #family_context+68
    lda a:ROOM
    beq :+
    ldy #late_context+68
:
    ldx #0
@allow:
    lda f:TOKEN_HISTORY,x
    ora f:TOKEN_HISTORY+2,x
    beq @next
    lda f:TOKEN_HISTORY,x
    cmp a:0,y
    beq :+
    cmp a:2,y
    bne @erase
:
    lda f:TOKEN_HISTORY+2,x
    cmp a:4,y
    beq @next
    cmp a:6,y
    beq @next
@erase:
    lda #0
    sta f:TOKEN_HISTORY,x
    sta f:TOKEN_HISTORY+2,x
@next:
    inx
    inx
    inx
    inx
    cpx #12
    bne @allow
.ifdef CLUB_LONG
    jsr read_long_page
.endif
    rts
@bad:
    rep #$20
    .a16
    rts
.endproc
.proc filed_tag
    .a16
    lda a:PAGE
    asl
    asl
    tax
    lda f:TOKEN_HISTORY,x
    beq @done
.ifdef CLUB_LONG
    jsr read_long_caption
    bne @done
    lda a:PAGE
    asl
    asl
    tax
.endif
    ldy #family_context+68
    lda a:ROOM
    beq :+
    ldy #late_context+68
:
    lda a:ROOM
    asl
    asl
    sta a:OBJ_COLOR
    lda f:TOKEN_HISTORY,x
    cmp a:2,y
    bne :+
    inc a:OBJ_COLOR
    inc a:OBJ_COLOR
:
    lda f:TOKEN_HISTORY+2,x
    cmp a:6,y
    bne :+
    inc a:OBJ_COLOR
:
    lda a:OBJ_COLOR
    asl
    tax
    lda responses,x
@done:
    rts
.endproc
.proc write_token_page
    .a8
    phx
    rep #$20
    .a16
    ldx #6
@shift:
    lda f:TOKEN_HISTORY,x
    sta f:TOKEN_HISTORY+4,x
    dex
    dex
    bpl @shift
    lda #0
    sta f:TOKEN_HISTORY
    sta f:TOKEN_HISTORY+2
    lda f:LIVE_FINISHED
    cmp #2
    bne @header
    lda comparison
    bne @header
    lda f:LIVE_IDS
    sta f:TOKEN_HISTORY
    lda f:LIVE_IDS+2
    sta f:TOKEN_HISTORY+2
@header:
    sep #$20
    .a8
    lda a:GEN
    sta f:PAYLOAD
    ldx #2
@facts:
    lda a:HISTORY,x
    sta f:PAYLOAD+1,x
    dex
    bpl @facts
    ldx #11
@words:
    lda f:TOKEN_HISTORY,x
    sta f:PAYLOAD+4,x
    dex
    bpl @words
    rep #$20
    .a16
    jsr archive_base
    sep #$20
    .a8
    lda #0
    jsr write_list::store
    inx
    ldy #0
@forward:
    phx
    tyx
    lda f:PAYLOAD,x
    plx
    jsr write_list::store
    inx
    iny
    cpy #16
    bne @forward
    ldy #0
@inverse:
    phx
    tyx
    lda f:PAYLOAD,x
    plx
    eor #255
    jsr write_list::store
    inx
    iny
    cpy #16
    bne @inverse
    rep #$20
    .a16
    jsr archive_base
    sep #$20
    .a8
    lda a:ROOM
    ora #$68
    jsr write_list::store
.ifdef CLUB_LONG
    jsr write_long_page
.endif
    plx
    rts
.endproc
.ifdef TRACE_STORES
.proc trace_token_store
    .a8
    phy
    ldy a:TRACE_N
    sta a:$0602,y
    rep #$20
    .a16
    txa
    sta a:$0600,y
    iny
    iny
    iny
    iny
    sty a:TRACE_N
    sep #$20
    .a8
    ply
    rts
.endproc
.endif

.ifdef CLUB_LONG
.include "club_long_archive.inc"
.endif
