; Sampler selection persists across edit/cancel. Rendering uses one right-padded
; row so that cycling from a longer label back to GREEDY erases old glyphs.
.proc draw_decode_setting
    sep #$30
    .a8
    .i8
    lda #19
    sta a:ROW
    lda #1
    sta a:COL
    lda f:TERMINAL_DECODE_MODE
    asl a
    asl a
    asl a
    asl a
    asl a
    tay
    ldx #28
@letter:
    lda labels,y
    cmp #32
    bne :+
    lda #64
:
    sec
    sbc #64
    phy
    phx
    jsr put_tile
    plx
    ply
    iny
    dex
    bne @letter
    rts
labels:
greedy: .byte "X DECODE   GREEDY"
    .res 32-(*-greedy),32
half: .byte "X DECODE   TOP TWO TEMP HALF"
    .res 32-(*-half),32
one: .byte "X DECODE   TOP TWO TEMP ONE"
    .res 32-(*-one),32
two: .byte "X DECODE   TOP TWO TEMP TWO"
    .res 32-(*-two),32
.endproc
