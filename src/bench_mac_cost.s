; One form and one interval per boot. Marking never splits the timed kernel.
; Exact preconditions for isolated intervals are seeded before the first mark.
.p816
.smart
.include "hw.inc"
.include "ppu_init.inc"
.include "mac_cost_input.inc"
.segment "CODE"
.include "mac_visible_marks.inc"
.if ::NMI_TEST
.proc display_nmi
    rep #$20
    .a16
    pha
    sep #$20
    .a8
    lda a:$4210
    stz a:$2121
    lda #$c2
    sta a:$2122
    lda #$38
    sta a:$2122
.if ::CLOBBER
    lda #$40
    sta a:$210d
.endif
    rep #$20
    .a16
    inc a:$0020
    pla
    rti
.endproc
.macro interrupt_before_second
.local skip
    php
    cpx #1+(FORM=1)
    bne skip
    wai
skip:
    plp
.endmacro
.endif
.proc stage
    .a8
    .i16
    ldx #0
    ldy #0
@copy:
    lda f:activation+CODE_BANK*$10000,x
    sta a:$0600,y
    iny
.if ::FORM = 1
    lda #0
    sta a:$0600,y
    iny
.endif
    inx
    cpx #WIDTH
    bne @copy
    rts
.endproc

.proc correct
    .a8
    .i16
    stz a:$0018
    stz a:$0019
.if ::FORM = 2
    lda a:$0600+WIDTH-1
    sta z:$1c
    ldx #0
term:
    stz z:$1b
    lda a:$0600,x
    sta z:$1c
    rep #$20
    .a16
    lda a:$0018
    sec
    sbc z:$35
    sta a:$0018
    sep #$20
    .a8
    inx
    cpx #WIDTH
    bne term
.endif
    rts
.endproc

.proc prime
    .a8
    .i16
    rep #$20
    .a16
.if ::FORM = 2
    lda a:$0018
.else
    lda #0
.endif
    sta a:$0012
    sep #$20
    .a8
    stz a:$0014
.if ::FORM = 2
    lda a:$0600+WIDTH-1
    sta z:$1c
.elseif ::FORM = 1
    stz z:$1c
.endif
    rts
.endproc

.macro repair_high
.local keep, increment, count
    bvc keep
    bmi increment
    dec a:$0014
    bra count
increment:
    inc a:$0014
count:
    inc a:$0015
keep:
.endmacro

.proc useful
    .a8
    .i16
    ldx #0
term:
.if ::NMI_TEST .and ::FORM <> 0
    interrupt_before_second
.endif
.if ::FORM = 1
    rep #$20
    .a16
weight:
    lda a:ROW_ADDRESS,x
    sta z:$1a
    lda a:$0600,x
    sta z:$1c
    lda a:$0012
    clc
    adc z:$35
.elseif ::FORM = 2
weight:
    lda a:ROW_ADDRESS,x
    sta z:$1b
    lda a:$0600,x
    sta z:$1c
    rep #$20
    .a16
    lda a:$0012
    clc
    adc z:$35
.else
    lda a:$0600,x
    sta z:$1b
.if ::NMI_TEST
    interrupt_before_second
.endif
    bpl @positive
    lda #$ff
    bra @sign
@positive:
    lda #0
@sign:
    sta z:$1b
weight:
    lda a:ROW_ADDRESS,x
    sta z:$1c
    rep #$20
    .a16
    lda a:$0012
    clc
    adc z:$34
.endif
    sta a:$0012
    sep #$20
    .a8
    repair_high
    inx
.if ::FORM = 1
    inx
.endif
    cpx #WIDTH*(1+(FORM=1))
    bne term
    rts
.endproc

; Reserve fixed space so reset path, source vector and timing marks have
; identical bus addresses in all forms, widths and isolated phases.
.assert (*-nmi)<$400,error,"row exceeds fixed slot"
.res $400-(*-nmi),$ea
.proc reset
    sei
    clc
    xce
    cld
    rep #$30
    .a16
    .i16
    ldx #$01ff
    txs
    phk
    plb
    lda #0
    tcd
    stz a:$0010
    stz a:$0014
    stz a:$0020
    lda #SEED_ACC
    sta a:$0012
    lda #SEED_CORRECTION
    sta a:$0018
    sep #$20
    .a8
    lda #$80
    sta INIDISP
    stz HDMAEN
    lda #FAST
    sta a:$420d
    jml f:@caller+CODE_BANK*$10000
@caller:
    ; The FastROM proof must stay in the first 96 reset bytes.
    ppu_quiet
.if ::NMI_TEST
    lda #1
    sta a:$2105
    stz a:$212c
    stz a:$212d
    lda #15
    sta INIDISP
.endif
    lda #$80
    sta NMITIMEN
    ldx #0
@seed:
    lda a:seed,x
    sta a:$0600,x
    inx
    cpx #WIDTH*2
    bne @seed
    lda #SEED_LATCH
    sta a:$211c
    ldx #DELAY
@delay:
    dex
    bne @delay
    ldx #0
    jsr mark
    jsr gate
    ldx #8
    jsr mark
    stz NMITIMEN
    lda a:$0020
    sta a:$0040
    phb
    pla
    sta a:$0041
    rep #$20
    .a16
    phd
    pla
    sta a:$0042
    sep #$20
    .a8
    lda #1
    sta a:$0010
@done:
    bra @done
.endproc
.proc gate
    .a8
    .i16
    phd
    phb
    rep #$20
    .a16
    lda #$2100
    tcd
    sep #$20
    .a8
    lda #WEIGHT_BANK
    pha
    plb
    ; Stage-only and complete start with poisoned destinations.
.if ::PHASE = 1 .or ::PHASE = 5
    jsr stage
.endif
.if (::PHASE = 2 .or ::PHASE = 5) .and ::FORM = 2
    jsr correct
.endif
.if ::PHASE = 3 .or ::PHASE = 5
    jsr prime
.endif
.if ::PHASE = 4 .or ::PHASE = 5
    jsr useful
.endif
.if ::PHASE >= 6
    ; One signed addition and the same repair sequence used in the row.
    rep #$20
    .a16
    lda #SEED_ACC
    clc
.if ::PHASE = 8
    adc #$ffff
.else
    adc #1
.endif
    sta a:$0012
    sep #$20
    .a8
    repair_high
.endif
    phb
    pla
    sta a:$0016
    phk
    pla
    sta a:$0017
    plb
    pld
    rts
.endproc
.assert (*-nmi)<$600,error,"row harness exceeds fixed slot"
.res $600-(*-nmi),$ea
.byte "MAC-COST-ROW",0
.word useful::weight
activation: .res WIDTH
seed: .res WIDTH*2
.segment "HEADER"
.byte "MAC ISOLATED ROW     "
.byte $20+FAST*$10,0,9,0,1,0,0
.word 0,0
.segment "VECTORS"
.if ::NMI_TEST
.word 0,0,nmi,nmi,nmi,display_nmi,0,nmi
.else
.word 0,0,nmi,nmi,nmi,nmi,0,nmi
.endif
.word 0,0,nmi,0,nmi,nmi,reset,nmi
