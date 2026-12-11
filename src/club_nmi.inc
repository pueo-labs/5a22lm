; Mode 1 stays resident. No matrix operand, D or data bank is touched.
; The stage timer runs even when the matrix is inside a long row.
    rep #$20
    .a16
.ifdef CLUB_LONG
    ; Publish one bead tile when the classifier has actually emitted a
    ; piece, on the meter row after WORDS. Tile 28 is not a letter or digit.
    ; No DMA, X, Y, direct page or multiplier access inside the wait NMI.
    lda f:$7e3698
    cmp f:$7e369a
    beq :+
    sta f:$7e369a
    clc
    adc #23*32+7
    sta f:$002116
    lda #28
    sta f:$002118
:
.endif
    lda f:$7e3650
    inc a
    sta f:$7e3650
    cmp f:$7e365a
    bcc :+
    lda #3
    bra @club_stop
:
    lda f:$004218
    eor f:$7e3652
    and f:$004218
    pha
    lda f:$004218
    sta f:$7e3652
    pla
    bit #$2000
    beq :+
    lda #2
    bra @club_stop
:
    bit #$8000
    beq :+
    lda #1
@club_stop:
    sta f:$7e3654
    sep #$20
    .a8
    lda #1
    sta f:$7e3205
    jmp @return
:
    .a16
    bit #$0080
    beq @club_pose
    lda f:$7e3656
    inc a
    sta f:$7e3656
    lda #16
    sta f:$7e3658
@club_pose:
    lda f:$7e3658
    beq @club_idle
    dec a
    sta f:$7e3658
    lda #10
    bra @club_hat
@club_idle:
    lda f:$7e3650
    and #32
    beq :+
    lda #10
    bra @club_hat
:
    lda #8
@club_hat:
    sep #$20
    .a8
    pha
    lda #0
    sta f:$002102
    sta f:$002103
    lda #121
    sta f:$002104
    lda #82
    sta f:$002104
    pla
    sta f:$002104
    lda #$30
    sta f:$002104
    ; Fall through to the shared return. Club builds omit the generic B tail.
