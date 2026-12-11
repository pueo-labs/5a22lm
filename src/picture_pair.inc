; Split the first interior " AND " into two learned panels. Retain the
; center eight columns of each model output at the original pixel scale.
; $1800 follows both gallery working pages.
PAIR_CELLS = $1800
.assert PAIR_CELLS >= $1400+1024, error, "pair image overlaps gallery"

.proc draw_subjects
    .a16
    .i16
    ldx #1
@scan:
    txa
    clc
    adc #6
    cmp a:SUBJECT_N
    bcs @single
    lda a:DRAFT,x
    ora #$2000
    cmp #$6120
    bne @next
    lda a:DRAFT+2,x
    ora #$2020
    cmp #$646e
    bne @next
    lda a:DRAFT+4,x
    and #255
    cmp #32
    beq @pair
@next:
    inx
    bra @scan
@single:
    lda a:SUBJECT_N
    jmp predict_cells
@pair:
    txa
    clc
    adc #5
    sta a:RIGHT_AT
    txa
    inc a
    jsr predict_cells
    ldy #0
    jsr keep_panel

    ; Rebase the already encoded right caption after its intercept. Its
    ; first bigram starts at zero. All later bigrams already match.
    ldx a:RIGHT_AT
    lda a:DRAFT,x
    and #255
    cmp #'A'
    bcc :+
    cmp #'Z'+1
    bcs :+
    ora #$20
:
    and #63
    sep #$20
    .a8
    sta a:FEATURES+1
    rep #$20
    .a16
    lda a:SUBJECT_N
    sec
    sbc a:RIGHT_AT
    sta a:N
    ldy #2
    inx
    inx
    sep #$20
    .a8
@copy:
    cpy a:N
    beq @ready
    lda a:FEATURES,x
    sta a:FEATURES,y
    inx
    iny
    bra @copy
@ready:
    rep #$20
    .a16
    lda a:N
    jsr predict_cells
    ldy #8
    jsr keep_panel
    ldx #0
@finish:
    lda a:PAIR_CELLS,x
    sta a:CELLS,x
    inx
    inx
    cpx #192
    bne @finish
    rts
.endproc

.proc keep_panel
    .a16
    .i16
    ldx #4
@row:
    .repeat 4
        lda a:CELLS,x
        sta a:PAIR_CELLS,y
        inx
        inx
        iny
        iny
    .endrepeat
    tya
    clc
    adc #8
    tay
    txa
    clc
    adc #8
    tax
    cpx #196
    bne @row
    rts
.endproc
