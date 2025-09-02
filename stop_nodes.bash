#!/bin/bash 
kill $( ps | grep new_node | awk '{print $1}' ) 