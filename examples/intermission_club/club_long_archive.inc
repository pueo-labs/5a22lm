; Keep the first 33 bytes as a readable short record. Its extension stores
; nine literal token low bytes. The room vocabulary fixes bit eight to one.
.proc clear_long_history
    .a16
    lda #0
    ldx #8
@clear:
    sta f:LONG_HISTORY,x
    dex
    dex
    bpl @clear
    rts
.endproc
.proc read_long_page
    .a16
    jsr archive_base
    sep #$20
    .a8
    lda a:ROOM
    ora #$62
    cmp f:SAVE+33,x
    bne @bad
    lda a:GEN
    cmp f:SAVE+34,x
    bne @bad
    ldy #0
@facts:
    lda a:HISTORY,y
    cmp f:SAVE+35,x
    bne @bad
    iny
    inx
    cpy #3
    bne @facts
    dex
    dex
    dex
    ldy #13
@pairs:
    lda f:SAVE+34,x
    eor f:SAVE+47,x
    cmp #255
    bne @bad
    inx
    dey
    bne @pairs
    rep #$20
    .a16
    jsr archive_base
    sep #$20
    .a8
    ldy #0
@load:
    lda f:SAVE+38,x
    phx
    tyx
    sta f:LONG_HISTORY,x
    plx
    iny
    inx
    cpy #9
    bne @load
@bad:
    rep #$20
    .a16
    rts
.endproc
.proc read_long_caption
    .a16
    jsr prepare_long
    lda a:PAGE
    asl
    asl
    tax
    lda f:TOKEN_HISTORY,x
    sta f:LONG_IDS
    lda f:TOKEN_HISTORY+2,x
    sta f:LONG_IDS+2
    lda a:PAGE
    asl
    clc
    adc a:PAGE
    tax
    ldy #8
@allow:
    lda f:LONG_HISTORY,x
    and #255
    ora #256
    phx
    tyx
    cmp f:LONG_WORDS,x
    beq @valid
    cmp f:LONG_WORDS+2,x
    bne @bad
@valid:
    pha
    txa
    lsr
    tax
    pla
    sta f:LONG_IDS,x
    plx
    inx
    iny
    iny
    iny
    iny
    cpy #20
    bne @allow
    jmp format_live_long
@bad:
    plx
    lda #0
    sta f:LONG_IDS+4
    rts
.endproc
.proc write_long_page
    .a8
    rep #$20
    .a16
    ldx #5
    sep #$20
    .a8
@shift:
    lda f:LONG_HISTORY,x
    sta f:LONG_HISTORY+3,x
    dex
    bpl @shift
    lda #0
    sta f:LONG_HISTORY
    sta f:LONG_HISTORY+1
    sta f:LONG_HISTORY+2
    lda f:LIVE_FINISHED
    cmp #2
    bne @header
    lda comparison
    bne @header
    lda f:LONG_IDS+5
    cmp #1
    bne @header
    lda f:LONG_IDS+4
    sta f:LONG_HISTORY
    lda f:LONG_IDS+6
    sta f:LONG_HISTORY+1
    lda f:LONG_IDS+8
    sta f:LONG_HISTORY+2
@header:
    lda a:GEN
    sta f:LONG_PAGE
    ldx #2
@facts:
    lda a:HISTORY,x
    sta f:LONG_PAGE+1,x
    dex
    bpl @facts
    ldx #8
@save:
    lda f:LONG_HISTORY,x
    sta f:LONG_PAGE+4,x
    dex
    bpl @save
    rep #$20
    .a16
    jsr archive_base
    txa
    clc
    adc #33
    tax
    phx
    sep #$20
    .a8
    lda #0
    jsr write_list::store
    ldy #0
@bytes:
    inx
    phx
    tyx
    lda f:LONG_PAGE,x
    plx
    jsr write_list::store
    iny
    cpy #13
    bne @bytes
    ldy #0
@inverse:
    inx
    phx
    tyx
    lda f:LONG_PAGE,x
    plx
    eor #255
    jsr write_list::store
    iny
    cpy #13
    bne @inverse
    plx
    lda a:ROOM
    ora #$62
    jmp write_list::store
.endproc
