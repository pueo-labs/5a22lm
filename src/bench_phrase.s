.p816
.smart
.segment "CODE"
PHRASE_LOGITS = $1800
PHRASE_WORK = $0800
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
    lda #0
    tcd
    phk
    plb
    ldx #0
@copy:
    lda a:input,x
    sta a:PHRASE_LOGITS,x
    inx
    inx
    cpx #1024
    bne @copy
    ldx a:chosen
    jsr phrase_logp
    sta a:$0400
    lda #1
    sta a:$0010
@done:
    bra @done
.endproc
.include "phrase_logp.inc"
rti_stub: rti
.byte "TOKENS4SNES-PHRASE",0
chosen: .word 0
input: .res 1024
phrase_correction: .res 890
.segment "HEADER"
.byte "PHRASE LOG PROB      "
.byte $20,0,5,0,1,0,0
.word 0,0
.segment "VECTORS"
.word 0,0,rti_stub,rti_stub,rti_stub,rti_stub,0,rti_stub
.word 0,0,rti_stub,0,rti_stub,rti_stub,reset,rti_stub
