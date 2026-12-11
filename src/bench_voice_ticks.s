; Replay the duration selector on 256 held-out phone and phrase-edge pairs.
.p816
.smart
.segment "CODE"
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
    stz a:$0010
    ldy #0
@phone:
    lda events,y
    and #$007f
    tax
    sep #$20
    .a8
    lda durations,x
    sta a:$0400,y
    rep #$20
    .a16
    iny
    cpy #256
    bne @phone
    lda #1
    sta a:$0010
@stop:
    bra @stop
.endproc
rti_stub: rti
.byte "TOKENS4SNES-DURATION",0
durations: .res 128
events: .res 256
.segment "HEADER"
.byte "VOICE DURATION STUDY "
.byte $20,0,5,0,1,0,0
.word 0,0
.segment "VECTORS"
.word 0,0,rti_stub,0,rti_stub,rti_stub,rti_stub,rti_stub
.word 0,0,rti_stub,0,rti_stub,rti_stub,reset,rti_stub
