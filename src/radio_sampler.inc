; Shared between the scene bank and the classifier bank.
PULSE_SEED = $7e33e4
PULSE_STATE = $7e33e6

.if .defined(NIGHT_OUTPUT) .or .defined(SAVED_REPLAY)
; Temperature 1, top two of the 512 signed Q9 logits. A tie favors the lower ID.
; The primary greedy scan has already populated $1c00 and its biased score $1c02.
.proc radio_sample
    .a16
    .i16
    lda f:PULSE_STATE
    bne :+
    rts
:
    lsr a
    bcc :+
    eor #$b400
:
    sta f:PULSE_STATE
    lda a:$1c00
    asl a
    sta a:$1c04
    tax
    beq :+
    ldx #0
    bra @initial
:
    ldx #2
@initial:
    lda a:$1800,x
    eor #$8000
    sta a:$1c06
    stx a:$1c08
    ldx #0
@candidate:
    cpx a:$1c04
    beq @next
    lda a:$1800,x
    eor #$8000
    cmp a:$1c06
    bcc @next
    beq @next
    sta a:$1c06
    stx a:$1c08
@next:
    inx
    inx
    cpx #1024
    bne @candidate
    lda a:$1c02
    sec
    sbc a:$1c06
    cmp #6140
    bcs @done
    clc
    adc #4
    lsr a
    lsr a
    and #$fffe
    tax
    lda f:$0efa00,x
    beq @done
    cmp f:PULSE_STATE
    beq @second
    bcs @done
@second:
    lda a:$1c08
    lsr a
    sta a:$1c00
@done:
    rts
.endproc
.endif
