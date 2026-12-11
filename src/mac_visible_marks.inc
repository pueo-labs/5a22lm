.proc nmi
    rep #$20
    .a16
    pha
    sep #$20
    .a8
    lda a:$4210
    rep #$20
    .a16
    inc a:$0020
    pla
    rti
.endproc

.proc mark
    .a8
    .i16
    rep #$20
    .a16
    lda a:$0020
    sta a:$0030,x
    sep #$20
    .a8
    lda a:$213f
    lda a:$2137
    lda a:$213c
    sta a:$0032,x
    lda a:$213c
    and #1
    sta a:$0033,x
    lda a:$213d
    sta a:$0034,x
    lda a:$213d
    and #1
    sta a:$0035,x
    lda a:$213f
    sta a:$0036,x
    rts
.endproc
