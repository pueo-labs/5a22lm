SAVE=$700000
RECORD=$0080
GEN=RECORD
BOOTS=RECORD+2
COLD=RECORD+4
COUNT=RECORD+5
ENTRIES=RECORD+6
SLOT=$0090
STORES=$0092
.segment "SAVE_LAYOUT"
.byte "T4SR",1,9
.faraddr SAVE
.word 32,25
.byte 2
.segment "CODE"
.proc load_log
    .a16
    ldx #32
    stx a:SLOT
    ldx #0
    jsr valid
    bcc @other
    ldx #32
    jsr valid
    bcc @zero
    lda f:SAVE+33
    sec
    sbc f:SAVE+1
    cmp #1
    beq @read
@zero:
    ldx #0
    bra @read
@other:
    ldx #32
    jsr valid
    bcc @fresh
@read:
    stx a:SLOT
    ldy #0
@copy:
    lda f:SAVE+1,x
    sta a:RECORD,y
    inx
    inx
    iny
    iny
    cpy #12
    bne @copy
    lda a:COLD
    clc
    adc #17
    and #127
    bra @boot
@fresh:
    lda #1
@boot:
    sta a:EDITION
    sep #$20
    .a8
    sta a:COLD
    rep #$20
    .a16
    inc a:BOOTS
    jmp save_log
valid:
    phx
    sep #$20
    .a8
    lda f:SAVE,x
    cmp #$a7
    bne @bad
    lda f:SAVE+5,x
    bmi @bad
    lda f:SAVE+6,x
    cmp #4
    bcs @bad
    ldy #3
@entries:
    lda f:SAVE+7,x
    bmi @bad
    lda f:SAVE+8,x
    cmp #2
    bcs @bad
    inx
    inx
    dey
    bne @entries
    plx
    phx
    ldy #12
@pairs:
    lda f:SAVE+1,x
    eor f:SAVE+13,x
    cmp #255
    bne @bad
    inx
    dey
    bne @pairs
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
.proc append
    .a16
    lda a:ENTRIES+2
    sta a:ENTRIES+4
    lda a:ENTRIES
    sta a:ENTRIES+2
    sep #$20
    .a8
    lda a:EDITION
    sta a:ENTRIES
    lda a:REEL
    sta a:ENTRIES+1
    lda a:COUNT
    cmp #3
    beq :+
    inc a:COUNT
:
    rep #$20
    .a16
.endproc
.proc save_log
    .a16
    inc a:GEN
    lda a:SLOT
    eor #32
    sta a:SLOT
    tax
    stz a:STORES
    sep #$20
    .a8
    lda #0
    jsr store
    ldy #0
@body:
    inx
    lda a:RECORD,y
    jsr store
    iny
    cpy #12
    bne @body
    ldy #0
@inverse:
    inx
    lda a:RECORD,y
    eor #255
    jsr store
    iny
    cpy #12
    bne @inverse
    ldx a:SLOT
    lda #$a7
    jsr store
    rep #$20
    .a16
    rts
store:
    sta f:SAVE,x
.ifdef TRACE_STORES
    phy
    ldy a:STORES
    sta a:$0601,y
    txa
    sta a:$0600,y
    iny
    iny
    sty a:STORES
    ply
.endif
    rts
.endproc
