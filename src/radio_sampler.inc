; Shared between the scene bank and the classifier bank.
PULSE_SEED = $7e33e4
PULSE_STATE = $7e33e6

.if .defined(NIGHT_OUTPUT) .or .defined(SAVED_REPLAY) .or .defined(TERMINAL_SETTINGS)
; Top two of the 512 signed Q9 logits. A tie favors the lower ID.
; Radio uses temperature one. The terminal also supports half and two.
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
.ifdef DRY_OUTPUT
    lda f:$7e3400,x
.else
    lda a:$1800,x
.endif
    eor #$8000
    sta a:$1c06
    stx a:$1c08
    ldx #0
@candidate:
    cpx a:$1c04
    beq @next
.ifdef DRY_OUTPUT
    lda f:$7e3400,x
.else
    lda a:$1800,x
.endif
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
.ifdef TERMINAL_SETTINGS
    sta a:$1c0c
    lda f:TERMINAL_DECODE_MODE
    cmp #1
    beq @half
    cmp #3
    beq @twice
    lda a:$1c0c
.endif
    cmp #6140
    bcs @done
    clc
    adc #4
    lsr a
    lsr a
.ifdef TERMINAL_SETTINGS
    bra @index
@half:
    lda a:$1c0c
    cmp #3070
    bcs @done
    clc
    adc #2
    lsr a
    bra @index
@twice:
    lda a:$1c0c
    cmp #12280
    bcs @done
    clc
    adc #8
    lsr a
    lsr a
    lsr a
@index:
.endif
    and #$fffe
    tax
.ifdef TERMINAL_SETTINGS
    lda f:$0dfa00,x
.else
    lda f:$0efa00,x
.endif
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
